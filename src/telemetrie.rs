//! What the board tells Sentry from the field: crashes, errors and a heartbeat.

use alloc::string::String;
use core::fmt::Write;

use embassy_futures::select::{Either, select};
use embassy_sync::{blocking_mutex::raw::NoopRawMutex, mutex::Mutex};
use embassy_time::{Duration, Instant, Ticker};
use esp_hal::rng::Rng;

use crate::{
    Netrimis, RaportorCrash, VERSIUNE,
    descarcare::{Descarcator, Eroare},
    jurnal::{ERORI, Linie},
    raporteaza_crash, sentry,
};

/// How often the board says it is alive. Sentry alerts when it stops.
const PULS_ORE: u64 = 4;
/// Attempts, failed ones too: something failing in a loop must not keep the board
/// busy or use up the Sentry quota.
const ERORI_PE_PULS: u8 = 5;

struct Sentry {
    descarcator: Mutex<NoopRawMutex, Descarcator>,
    dsn: sentry::Dsn<'static>,
    placa: String,
    inainte: &'static str,
}

impl Sentry {
    async fn data(&self) -> Option<heapless::String<20>> {
        self.descarcator.lock().await.data.clone()
    }

    fn context<'a>(&'a self, data: &'a Option<heapless::String<20>>) -> sentry::Context<'a> {
        sentry::Context {
            placa: &self.placa,
            versiune: VERSIUNE,
            uptime_s: Instant::now().as_secs(),
            heap_liber: esp_alloc::HEAP.free(),
            pornit: data.as_deref(),
        }
    }

    /// `scrie` gets a fresh event id.
    async fn trimite(
        &self,
        scrie: impl FnOnce(&mut String, &str) -> core::fmt::Result,
    ) -> Result<(), Netrimis> {
        let rng = Rng::new();
        let mut id = String::new();
        for _ in 0..4 {
            let _ = write!(id, "{:08x}", rng.random());
        }
        let (mut adresa, mut plic, mut auth) = (String::new(), String::new(), String::new());
        let _ = self.dsn.adresa(&mut adresa);
        let _ = write!(
            auth,
            "Sentry sentry_version=7, sentry_key={}",
            self.dsn.cheie
        );
        let _ = scrie(&mut plic, &id);

        let mut descarcator = self.descarcator.lock().await;
        match descarcator.posteaza(&adresa, &auth, plic.as_bytes()).await {
            Ok(()) => Ok(()),
            // Sending the same thing again cannot help, so drop it.
            Err(Eroare::Status(cod @ 400..=499)) if cod != 429 => {
                log::warn!("Sentry a refuzat evenimentul: HTTP {cod}");
                Ok(())
            }
            Err(error) => {
                log::warn!("Sentry: {error}");
                Err(Netrimis)
            }
        }
    }
}

impl RaportorCrash for &Sentry {
    async fn trimite(&self, raport: &str) -> Result<(), Netrimis> {
        log::warn!("Trimit la Sentry: {raport}");
        let data = self.data().await;
        let context = self.context(&data);
        Sentry::trimite(self, |plic, id| {
            sentry::crash(plic, id, &context, raport, self.inainte)
        })
        .await
    }
}

/// Runs forever. `dsn` must already be valid.
pub async fn ruleaza(
    descarcator: Descarcator,
    dsn: &'static str,
    placa: String,
    inainte: &'static str,
) {
    let Some(dsn) = sentry::Dsn::parse(dsn) else {
        log::warn!("SENTRY_DSN invalid, fara telemetrie");
        return;
    };
    let sentry = Sentry {
        descarcator: Mutex::new(descarcator),
        dsn,
        placa,
        inainte,
    };
    raporteaza_crash(&sentry).await;

    // The first tick is one interval away, so report in right away too.
    let mut puls = Ticker::every(Duration::from_secs(PULS_ORE * 3600));
    let mut ultima = Linie::new();
    loop {
        let data = sentry.data().await;
        let context = sentry.context(&data);
        let _ = sentry
            .trimite(|plic, id| sentry::puls(plic, id, &context, PULS_ORE))
            .await;
        let mut ramase = ERORI_PE_PULS;
        ultima.clear();
        while let Either::Second(linie) = select(puls.next(), ERORI.receive()).await {
            // The same error repeating, such as no Wi-Fi, is sent once.
            if linie == ultima || ramase == 0 {
                continue;
            }
            // Being offline does not count as an attempt.
            sentry.descarcator.lock().await.asteapta_reteaua().await;
            let data = sentry.data().await;
            let context = sentry.context(&data);
            let _ = sentry
                .trimite(|plic, id| sentry::eroare(plic, id, &context, &linie))
                .await;
            ramase -= 1;
            ultima = linie;
        }
    }
}
