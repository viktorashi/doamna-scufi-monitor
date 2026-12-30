//! Pull-based updates: once per boot, look at the latest GitHub release.

use alloc::vec;
use embassy_time::{Duration, Instant, Timer};
use esp_bootloader_esp_idf::partitions::PartitionEntry;
use heapless::{String, Vec};
use sha2::{Digest, Sha256};

use crate::{
    Coada, Eveniment, FlashPartajat, Notifier, Partitii,
    cfg_layout::{CONFIG, INCERCARI_OTA, SECTOR},
    chei_crypto::Chei,
    descarcare::{Descarcator, Eroare},
    ota,
    pachet::{Config, MANIFEST, Manifest, PLIC_MAX, deschide_config},
    proba::ACTUALIZARI_MERG,
};

//TODO: who fills this?
const RELEASE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest/download/");
const INCERCARI: u64 = 3;
// A power cut during probation also costs one.
const INCERCARI_VERSIUNE: u32 = 3;
pub const VERSIUNE: u32 = match u32::from_str_radix(env!("FIRMWARE_VERSION"), 10) {
    Ok(versiune) => versiune,
    Err(_) => panic!("FIRMWARE_VERSION must be a number"),
};

#[derive(Clone, Copy)]
pub struct Stare {
    pub flash: &'static FlashPartajat,
    pub partitii: Partitii,
    pub chei_crypto: Chei,
    /// The newest stored config, if any.
    pub config: Option<(u64, &'static Config)>,
}

/// Probation asks for proof that this firmware can still be replaced.
pub async fn arata_ca_merge(descarcator: &mut Descarcator, stare: Stare) {
    let Some(semnare) = stare.chei_crypto.semnare_public else {
        return;
    };
    descarcator.asteapta_reteaua().await;
    loop {
        let manifest = descarca_mic::<MANIFEST>(descarcator, "manifest.bin").await;
        let gresit = match manifest {
            Ok(date) if Manifest::deschide(&date, &semnare).is_some() => break,
            Ok(_) => Eroare::Refuzat,
            Err(error) => error,
        };
        log::error!("Proba actualizare: {gresit}");
        Timer::after(Duration::from_secs(60)).await;
    }
    log::info!("Proba: actualizarile merg");
    ACTUALIZARI_MERG.signal(());
}

pub async fn actualizeaza(descarcator: &mut Descarcator, stare: Stare) {
    let Some(semnare_public) = stare.chei_crypto.semnare_public else {
        return;
    };
    descarcator.asteapta_reteaua().await;
    for incercare in 1..=INCERCARI {
        let inceput = Instant::now();
        // Separate checks, so a problem with one does not hold back the other.
        let config = config_nou(descarcator, &stare, &semnare_public).await;
        if matches!(config, Ok(true)) {
            Coada.notify(Eveniment::ConfigNou).await;
            reporneste().await;
        }
        let firmware = firmware_nou(descarcator, &stare, &semnare_public).await;
        if matches!(firmware, Ok(true)) {
            Coada.notify(Eveniment::FirmwareNou).await;
            reporneste().await;
        }
        if config.is_ok() && firmware.is_ok() {
            log::info!(
                "Actualizare: nimic nou (verificat in {} ms)",
                inceput.elapsed().as_millis()
            );
            return;
        }
        for (ce, rezultat) in [("config", config), ("firmware", firmware)] {
            if let Err(error) = rezultat {
                log::error!("Actualizare {ce}, incercarea {incercare}: {error}");
            }
        }
        if incercare < INCERCARI {
            Timer::after(Duration::from_secs(30 * incercare)).await;
        }
    }
}

/// Let queued events go out first: a reboot would drop them.
async fn reporneste() -> ! {
    let limita = Instant::now() + Duration::from_secs(60);
    while !Coada::goala() && Instant::now() < limita {
        Timer::after(Duration::from_secs(1)).await;
    }
    esp_hal::system::software_reset()
}

fn adresa(nume: &str) -> Result<String<200>, Eroare> {
    let mut url = String::new();
    url.push_str(RELEASE)
        .and_then(|()| url.push_str(nume))
        .map_err(|_| Eroare::Redirectare)?;
    Ok(url)
}

async fn descarca_mic<const N: usize>(
    descarcator: &mut Descarcator,
    nume: &str,
) -> Result<Vec<u8, N>, Eroare> {
    let mut date = Vec::new();
    descarcator
        .descarca(&adresa(nume)?, async |bucata| {
            date.extend_from_slice(bucata).map_err(|_| Eroare::Refuzat)
        })
        .await?;
    Ok(date)
}

/// Stores a newer, different config over the oldest slot. `true` if it did.
async fn config_nou(
    descarcator: &mut Descarcator,
    stare: &Stare,
    semnare_public: &[u8; 32],
) -> Result<bool, Eroare> {
    let plic = descarca_mic::<PLIC_MAX>(descarcator, "config.bin").await?;
    let (versiune, config) =
        deschide_config(&plic, &stare.chei_crypto.secret, semnare_public).ok_or(Eroare::Refuzat)?;
    // Older versions are replays; equal contents need no reboot.
    if stare
        .config
        .is_some_and(|(veche, curent)| versiune <= veche || *curent == config)
    {
        return Ok(false);
    }

    //TODO: kinda this whole thingamajing i feel like should be abstracted away by methods in ./flash.rs sau cv
    // vezi complaint in comment la firmware_now

    let mut flash = stare.flash.lock().await;
    let mut cfg = stare
        .partitii
        .cfg
        .as_flash_region(&mut flash)
        .map_err(|_| Eroare::Flash)?;
    let versiuni = CONFIG.map(|adresa| {
        let mut date = [0; PLIC_MAX];
        cfg.read(adresa, &mut date).ok()?;
        deschide_config(&date, &stare.chei_crypto.secret, semnare_public)
            .map(|(versiune, _)| versiune)
    });
    let tinta = CONFIG[usize::from(versiuni[1] < versiuni[0])];
    // Flash writes are whole words.
    let mut date = [0xff; PLIC_MAX];
    date[..plic.len()].copy_from_slice(&plic);
    cfg.erase(tinta, tinta + SECTOR)
        .and_then(|()| cfg.write(tinta, &date))
        .map_err(|_| Eroare::Flash)?;
    log::info!("Config versiunea {versiune} salvat");
    Ok(true)
}

/// Writes a newer signed firmware to the free slot and activates it. `true` if
/// it did.
async fn firmware_nou(
    descarcator: &mut Descarcator,
    stare: &Stare,
    semnare: &[u8; 32],
) -> Result<bool, Eroare> {
    let date = descarca_mic::<MANIFEST>(descarcator, "manifest.bin").await?;
    let manifest = Manifest::deschide(&date, semnare).ok_or(Eroare::Refuzat)?;
    if manifest.versiune <= VERSIUNE {
        return Ok(false);
    }
    let incercari = incercari_versiune(stare, manifest.versiune).await;
    if incercari >= INCERCARI_VERSIUNE {
        log::error!("Firmware {} a esuat deja, il sar", manifest.versiune);
        return Ok(false);
    }
    let slot = ota::slot_liber(&mut *stare.flash.lock().await).map_err(|_| Eroare::Flash)?;
    let partitie = stare.partitii.ota[slot];
    if manifest.marime > partitie.len() {
        return Err(Eroare::Refuzat);
    }

    log::info!("Descarc firmware {}", manifest.versiune);
    //TODO: just fele like ugly details like this and weird magic strings could be covered by
    //./flash.rs or whoever you feel is up for it
    //like i feel like there could be a pretty clean and beautiful back and forth, between
    //descarcator, și flash, PRIN ăsta (actualizare.rs) idk if that's the right architecture.
    //sauu poate printr-un FlashDownloader / FlashSaver sau cv? care nu se ocupa nici de chestii prea esoterice de
    //sectoare din flash, dar nici de rețea deloc, avand deja datele in memorie
    let mut sector = vec![0xff; SECTOR as usize].into_boxed_slice();
    let (mut plin, mut scris) = (0, 0);
    let mut amprenta = Sha256::new();
    descarcator
        .descarca(&adresa("firmware.bin")?, async |mut bucata| {
            if scris + (plin + bucata.len()) as u32 > manifest.marime {
                return Err(Eroare::Refuzat);
            }
            amprenta.update(bucata);
            while !bucata.is_empty() {
                let n = bucata.len().min(sector.len() - plin);
                sector[plin..plin + n].copy_from_slice(&bucata[..n]);
                (plin, bucata) = (plin + n, &bucata[n..]);
                if plin == sector.len() {
                    scrie_sector(stare.flash, partitie, scris, &sector).await?;
                    (plin, scris) = (0, scris + SECTOR);
                }
            }
            Ok(())
        })
        .await?;
    if scris + plin as u32 != manifest.marime || amprenta.finalize()[..] != manifest.amprenta {
        return Err(Eroare::Refuzat);
    }
    if plin > 0 {
        sector[plin..].fill(0xff);
        scrie_sector(stare.flash, partitie, scris, &sector).await?;
    }

    // TODO: vezi complaint in comment la config_now

    // Count before activating: the new image might never come back here.
    let mut flash = stare.flash.lock().await;
    let mut inregistrare = [0; 12];
    inregistrare[..4].copy_from_slice(b"SCT1");
    inregistrare[4..8].copy_from_slice(&manifest.versiune.to_le_bytes());
    inregistrare[8..].copy_from_slice(&(incercari + 1).to_le_bytes());
    let mut cfg = stare
        .partitii
        .cfg
        .as_flash_region(&mut flash)
        .map_err(|_| Eroare::Flash)?;
    cfg.erase(INCERCARI_OTA, INCERCARI_OTA + SECTOR)
        .and_then(|()| cfg.write(INCERCARI_OTA, &inregistrare))
        .map_err(|_| Eroare::Flash)?;
    ota::activeaza(&mut flash).map_err(|_| Eroare::Flash)?;
    Ok(true)
}

async fn incercari_versiune(stare: &Stare, versiune: u32) -> u32 {
    let mut flash = stare.flash.lock().await;
    let mut date = [0; 12];
    let citit = stare
        .partitii
        .cfg
        .as_flash_region(&mut flash)
        .is_ok_and(|mut cfg| cfg.read(INCERCARI_OTA, &mut date).is_ok());
    if citit && date[..4] == *b"SCT1" && date[4..8] == versiune.to_le_bytes() {
        u32::from_le_bytes([date[8], date[9], date[10], date[11]])
    } else {
        0
    }
}

/// Locks the flash per sector, so a button press is saved without waiting for
/// the whole download.
async fn scrie_sector(
    flash: &'static FlashPartajat,
    partitie: PartitionEntry,
    offset: u32,
    date: &[u8],
) -> Result<(), Eroare> {
    let mut flash = flash.lock().await;
    let mut regiune = partitie
        .as_flash_region(&mut flash)
        .map_err(|_| Eroare::Flash)?;
    regiune
        .erase(offset, offset + SECTOR)
        .and_then(|()| regiune.write(offset, date))
        .map_err(|_| Eroare::Flash)
}
