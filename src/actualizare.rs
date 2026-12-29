//! Pull-based updates: once per boot, look at the latest GitHub release.

use embassy_time::{Duration, Instant, Timer};
use heapless::{String, Vec};

use crate::{
    Coada, Eveniment, FlashPartajat, Notifier, Partitii,
    cfg_layout::{CONFIG, SECTOR},
    chei::Chei,
    descarcare::{Descarcator, Eroare},
    pachet::{Config, PLIC_MAX, deschide_config},
    raporteaza_memoria,
};

const ELIBERARE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest/download/");
const INCERCARI: u64 = 3;

#[derive(Clone, Copy)]
pub struct Stare {
    pub flash: &'static FlashPartajat,
    pub partitii: Partitii,
    pub chei: Chei,
    /// The newest stored config, if any.
    pub config: Option<(u64, &'static Config)>,
}

#[embassy_executor::task]
pub async fn actualizeaza(mut descarcator: Descarcator, stare: Stare) {
    let Some(semnare) = stare.chei.semnare else {
        return;
    };
    descarcator.asteapta_reteaua().await;
    for incercare in 1..=INCERCARI {
        let inceput = Instant::now();
        match config_nou(&mut descarcator, &stare, &semnare).await {
            Ok(true) => {
                Coada.notify(Eveniment::ConfigNou).await;
                reporneste().await;
            }
            Ok(false) => {
                raporteaza_memoria();
                log::info!(
                    "Actualizare: nimic nou (verificat in {} ms)",
                    inceput.elapsed().as_millis()
                );
                return;
            }
            Err(error) => log::error!("Actualizare: incercarea {incercare} a esuat: {error}"),
        }
        Timer::after(Duration::from_secs(30 * incercare)).await;
    }
}

/// Let queued events go out first: a reboot would drop them.
async fn reporneste() -> ! {
    let limita = Instant::now() + Duration::from_secs(60);
    while !Coada::goala() && Instant::now() < limita {
        Timer::after(Duration::from_secs(1)).await;
    }
    raporteaza_memoria();
    esp_hal::system::software_reset()
}

async fn descarca_mic<const N: usize>(
    descarcator: &mut Descarcator,
    nume: &str,
) -> Result<Vec<u8, N>, Eroare> {
    let mut url = String::<200>::new();
    url.push_str(ELIBERARE)
        .and_then(|()| url.push_str(nume))
        .map_err(|_| Eroare::Redirectare)?;
    let mut date = Vec::new();
    descarcator
        .descarca(&url, async |bucata| {
            date.extend_from_slice(bucata).map_err(|_| Eroare::Refuzat)
        })
        .await?;
    Ok(date)
}

/// Stores a newer, different config over the oldest slot. `true` if it did.
async fn config_nou(
    descarcator: &mut Descarcator,
    stare: &Stare,
    semnare: &[u8; 32],
) -> Result<bool, Eroare> {
    let plic = descarca_mic::<PLIC_MAX>(descarcator, "config.bin").await?;
    let (versiune, config) =
        deschide_config(&plic, &stare.chei.secret, semnare).ok_or(Eroare::Refuzat)?;
    // Older versions are replays; equal contents need no reboot.
    if stare
        .config
        .is_some_and(|(veche, curent)| versiune <= veche || *curent == config)
    {
        return Ok(false);
    }

    let mut flash = stare.flash.lock().await;
    let mut cfg = stare
        .partitii
        .cfg
        .as_flash_region(&mut flash)
        .map_err(|_| Eroare::Refuzat)?;
    let versiuni = CONFIG.map(|adresa| {
        let mut date = [0; PLIC_MAX];
        cfg.read(adresa, &mut date).ok()?;
        deschide_config(&date, &stare.chei.secret, semnare).map(|(versiune, _)| versiune)
    });
    let tinta = CONFIG[usize::from(versiuni[1] < versiuni[0])];
    // Flash writes are whole words.
    let mut date = [0xff; PLIC_MAX];
    date[..plic.len()].copy_from_slice(&plic);
    cfg.erase(tinta, tinta + SECTOR)
        .and_then(|()| cfg.write(tinta, &date))
        .map_err(|_| Eroare::Refuzat)?;
    log::info!("Config versiunea {versiune} salvat");
    Ok(true)
}
