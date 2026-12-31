//! Pull-based updates: once per boot, look at the latest GitHub release.

use embassy_time::{Duration, Instant, Timer};
use heapless::{String, Vec};
use sha2::{Digest, Sha256};
use strum::IntoStaticStr;

use crate::{
    Coada, Eveniment, FlashPartajat, Notifier, Partitii,
    chei_crypto::Chei,
    descarcare::{Descarcator, Eroare},
    flash::ScriitorFirmware,
    pachet::{Config, MANIFEST, Manifest, PLIC_MAX, deschide_config},
    proba::ACTUALIZARI_MERG,
};

// gets filled by Cargo.toml's package.
const RELEASE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest/download/");
// Release assets.
#[derive(IntoStaticStr)]
enum ReleaseAssetFile {
    #[strum(serialize = "config.bin")]
    Config,
    #[strum(serialize = "manifest.bin")]
    Manifest,
    #[strum(serialize = "firmware.bin")]
    Firmware,
    #[strum(serialize = "sursa.bin")]
    Source,
}
const INCERCARI: u64 = 3;
// A power cut during probation also costs one.
const INCERCARI_VERSIUNE: u32 = 3;
pub const VERSIUNE: u32 = match u32::from_str_radix(env!("FIRMWARE_VERSION"), 10) {
    Ok(versiune) => versiune,
    Err(_) => panic!("FIRMWARE_VERSION must be a number"),
};

const SURSA: &str = env!("FIRMWARE_SOURCE");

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
        let gresit = match descarca_manifest(descarcator, &semnare).await {
            Ok(_) => break,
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

fn adresa(fisier: ReleaseAssetFile) -> Result<String<200>, Eroare> {
    let mut url = String::new();
    url.push_str(RELEASE)
        .and_then(|()| url.push_str(fisier.into()))
        .map_err(|_| Eroare::Redirectare)?;
    Ok(url)
}

async fn descarca_mic<const N: usize>(
    descarcator: &mut Descarcator,
    fisier: ReleaseAssetFile,
) -> Result<Vec<u8, N>, Eroare> {
    let mut date = Vec::new();
    descarcator
        .descarca(&adresa(fisier)?, async |bucata| {
            date.extend_from_slice(bucata).map_err(|_| Eroare::Refuzat)
        })
        .await?;
    Ok(date)
}

async fn descarca_manifest(
    descarcator: &mut Descarcator,
    semnare: &[u8; 32],
) -> Result<Manifest, Eroare> {
    let date = descarca_mic::<MANIFEST>(descarcator, ReleaseAssetFile::Manifest).await?;
    Manifest::deschide(&date, semnare).ok_or(Eroare::Refuzat)
}

/// Stores a newer, different config over the oldest slot. `true` if it did.
async fn config_nou(
    descarcator: &mut Descarcator,
    stare: &Stare,
    semnare_public: &[u8; 32],
) -> Result<bool, Eroare> {
    let plic = descarca_mic::<PLIC_MAX>(descarcator, ReleaseAssetFile::Config).await?;
    let (versiune, config) =
        deschide_config(&plic, &stare.chei_crypto.secret, semnare_public).ok_or(Eroare::Refuzat)?;
    // Older versions are replays; equal contents need no reboot.
    if stare
        .config
        .is_some_and(|(veche, curent)| versiune <= veche || *curent == config)
    {
        return Ok(false);
    }

    stare.partitii.salveaza_config(
        &mut *stare.flash.lock().await,
        &stare.chei_crypto,
        semnare_public,
        &plic,
    )?;
    log::info!("Config versiunea {versiune} salvat");
    Ok(true)
}

/// Whether that release was built from the running firmware's sources, e.g.
/// flashed over USB before it got released.
async fn aceeasi_sursa(
    descarcator: &mut Descarcator,
    semnare: &[u8; 32],
    versiune: u32,
) -> Result<bool, Eroare> {
    let date = match descarca_mic::<MANIFEST>(descarcator, ReleaseAssetFile::Source).await {
        // Releases from before this file existed.
        Err(Eroare::Status(404)) => return Ok(false),
        date => date?,
    };
    let sursa = Manifest::deschide(&date, semnare).ok_or(Eroare::Refuzat)?;
    Ok(sursa.versiune == versiune && sursa.amprenta[..] == Sha256::digest(SURSA)[..])
}

/// Writes a newer signed firmware to the free slot and activates it. `true` if
/// it did.
async fn firmware_nou(
    descarcator: &mut Descarcator,
    stare: &Stare,
    semnare: &[u8; 32],
) -> Result<bool, Eroare> {
    let manifest = descarca_manifest(descarcator, semnare).await?;
    if manifest.versiune <= VERSIUNE {
        return Ok(false);
    }
    if aceeasi_sursa(descarcator, semnare, manifest.versiune).await? {
        log::info!("Firmware {} are sursa mea, il am deja", manifest.versiune);
        return Ok(false);
    }
    let incercari = stare
        .partitii
        .incercari_ota(&mut *stare.flash.lock().await, manifest.versiune);
    if incercari >= INCERCARI_VERSIUNE {
        log::error!("Firmware {} a esuat deja, il sar", manifest.versiune);
        return Ok(false);
    }
    let mut scriitor = ScriitorFirmware::nou(stare.flash, &stare.partitii).await?;
    if manifest.marime > scriitor.capacitate() {
        return Err(Eroare::Refuzat);
    }

    log::info!("Descarc firmware {}", manifest.versiune);
    let mut amprenta = Sha256::new();
    descarcator
        .descarca(&adresa(ReleaseAssetFile::Firmware)?, async |bucata| {
            if scriitor.lungime() + bucata.len() as u32 > manifest.marime {
                return Err(Eroare::Refuzat);
            }
            amprenta.update(bucata);
            Ok(scriitor.adauga(bucata).await?)
        })
        .await?;
    if scriitor.lungime() != manifest.marime || amprenta.finalize()[..] != manifest.amprenta {
        return Err(Eroare::Refuzat);
    }
    scriitor.termina().await?;

    stare
        .partitii
        .activeaza_firmware(&mut *stare.flash.lock().await, manifest.versiune)?;
    Ok(true)
}
