use core::{
    fmt::{self, Write},
    panic::PanicInfo,
};

use embassy_time::{Duration, Timer};
use esp_backtrace::Backtrace;
use esp_hal::{rtc_cntl::SocResetReason, system::reset_reason};
use heapless::{String, Vec};
use portable_atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};

use crate::{VERSIUNE, proba::noteaza_cadere, sentry::IdDepanare};

const CAPACITATE: usize = 512;

// RTC memory survives a software reset (not a power cut), and writing it from a
// panic handler is far safer than writing flash. Atomics only to share it without
// `unsafe`: there is one writer at a time, so relaxed ordering is enough.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static BUFFER: [AtomicU8; CAPACITATE] = [const { AtomicU8::new(0) }; CAPACITATE];
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static LUNGIME: AtomicU32 = AtomicU32::new(0);
/// The version that was running before this boot, for resets without a panic.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static ULTIMA_VERSIUNE: AtomicU32 = AtomicU32::new(0);

/// The report was not delivered and should be offered again.
#[derive(Debug)]
pub struct Netrimis;

pub trait RaportorCrash {
    fn trimite(&self, raport: &str) -> impl core::future::Future<Output = Result<(), Netrimis>>;
}

pub struct DebugRaportorCrash;

impl RaportorCrash for DebugRaportorCrash {
    async fn trimite(&self, raport: &str) -> Result<(), Netrimis> {
        log::error!("Crash inainte de restart: {raport}");
        Ok(())
    }
}

/// Truncates instead of failing, so a long message still leaves a report.
struct Scriitor;

impl Write for Scriitor {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        let inceput = LUNGIME.load(Relaxed) as usize;
        let libere = BUFFER.get(inceput..).unwrap_or_default();
        for (celula, byte) in libere.iter().zip(text.bytes()) {
            celula.store(byte, Relaxed);
        }
        let n = text.len().min(libere.len());
        LUNGIME.store((inceput + n) as u32, Relaxed);
        Ok(())
    }
}

pub fn salveaza_si_reporneste(info: &PanicInfo) -> ! {
    log::error!("{info}");
    noteaza_cadere();
    LUNGIME.store(0, Relaxed);
    // Which firmware crashed: after a rollback another one reads the report.
    // The backtrace next: an exception message alone can fill the buffer.
    // The image id too, so the addresses are decoded against the right build.
    let _ = write!(Scriitor, "fw {VERSIUNE} img {} backtrace:", id_depanare());
    for frame in Backtrace::capture().frames() {
        let _ = write!(Scriitor, " {:#x}", frame.program_counter());
    }
    let _ = write!(Scriitor, "\n{info}");
    esp_hal::system::software_reset()
}

fn id_depanare() -> IdDepanare {
    // Start of `.text`, mapped from flash. It only allows whole, aligned words.
    const COD: *const u32 = 0x400d_0020 as *const u32;
    // SAFETY: the running code is mapped there and is far longer than 4 KiB.
    let cuvinte = (0..1024).map(|i| unsafe { COD.add(i).read_volatile() });
    IdDepanare::din_cod(cuvinte.flat_map(u32::to_le_bytes))
}

/// A watchdawg that could not run its interrupt resets without a panic, so write
/// that report now. Call once, early in `main`.
pub fn noteaza_resetarea() {
    use SocResetReason::*;

    let anterioara = ULTIMA_VERSIUNE.swap(VERSIUNE, Relaxed);
    if let Some(motiv @ (CoreMwdt0 | CoreMwdt1 | CoreRtcWdt | CpuMwdt0 | Cpu0RtcWdt | SysRtcWdt)) =
        reset_reason()
    {
        noteaza_cadere();
        LUNGIME.store(0, Relaxed);
        let _ = write!(Scriitor, "fw {anterioara} resetat de watchdawg: {motiv:?}");
    }
}

/// Hands the pending report to `raportor` until it is accepted. It stays in RTC
/// memory until then, so it also survives resets, but not a power cut.
pub async fn raporteaza_crash(raportor: impl RaportorCrash) {
    let Some(raport) = raport() else { return };
    let mut pauza = 5;
    while raportor.trimite(&raport).await.is_err() {
        Timer::after(Duration::from_secs(pauza)).await;
        pauza = (pauza * 2).min(600);
    }
    LUNGIME.store(0, Relaxed);
}

fn raport() -> Option<String<CAPACITATE>> {
    let lungime = LUNGIME.load(Relaxed) as usize;
    let bytes: Vec<u8, CAPACITATE> = BUFFER
        .get(..lungime)
        .filter(|celule| !celule.is_empty())?
        .iter()
        .map(|celula| celula.load(Relaxed))
        .collect();
    // Truncation can split a multi-byte character.
    let valid = match core::str::from_utf8(&bytes) {
        Ok(text) => text,
        Err(err) => core::str::from_utf8(&bytes[..err.valid_up_to()]).ok()?,
    };
    String::try_from(valid).ok()
}
