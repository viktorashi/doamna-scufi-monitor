//! Safety net for updates. Anything bad ends in a reset (panic, watchdawg, the
//! deadline below), so that is the only thing to catch:
//!
//! - a new image is on probation: the bootloader takes the old one back on any
//!   reset, until it has run for a while and shown it can still fetch updates;
//! - later, crashing again and again also brings the other image back.

use embassy_futures::join::join;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Timer, with_timeout};
use portable_atomic::{AtomicU32, Ordering::Relaxed};

use crate::{Coada, Eveniment, FlashPartajat, Notifier, ota};

/// Uptime a firmware has to survive.
const DOVADA: Duration = Duration::from_secs(10 * 60);
/// Probation that has not passed by now has failed.
const TERMEN: Duration = Duration::from_secs(30 * 60);
const CADERI_MAX: u32 = 3;

/// Crashes without surviving `DOVADA` in between. A power cut zeroes it.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static CADERI: AtomicU32 = AtomicU32::new(0);

/// The updater reached a release signed with our key.
pub(crate) static ACTUALIZARI_MERG: Signal<CriticalSectionRawMutex, ()> = Signal::new();
pub(crate) static TRECUTA: Signal<CriticalSectionRawMutex, ()> = Signal::new();

pub(crate) fn noteaza_cadere() {
    CADERI.fetch_add(1, Relaxed);
}

/// Call before anything that could crash. `true` while on probation.
pub async fn verifica_plasa(flash: &'static FlashPartajat) -> bool {
    let mut flash = flash.lock().await;
    let in_proba = ota::in_probation(&mut flash);
    // On probation the bootloader already does this after one crash.
    if !in_proba && CADERI.load(Relaxed) >= CADERI_MAX {
        CADERI.store(0, Relaxed);
        log::error!("{CADERI_MAX} caderi la rand, trec pe cealalta imagine");
        if ota::revino(&mut flash).is_ok() {
            esp_hal::system::software_reset();
        }
    }
    in_proba
}

pub async fn dovedeste(flash: &'static FlashPartajat, in_proba: bool) {
    if !in_proba {
        Timer::after(DOVADA).await;
        CADERI.store(0, Relaxed);
        return;
    }
    let dovezi = join(Timer::after(DOVADA), ACTUALIZARI_MERG.wait());
    if with_timeout(TERMEN, dovezi).await.is_err() {
        panic!("firmware nou: nu ajunge la actualizari, revin la cel vechi");
    }
    if ota::confirma_firmware(&mut *flash.lock().await) {
        CADERI.store(0, Relaxed);
        Coada.notify(Eveniment::FirmwareNou).await;
        TRECUTA.signal(());
    }
}
