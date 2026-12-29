use core::{
    fmt::{self, Write},
    panic::PanicInfo,
};

use embassy_time::{Duration, Timer};
use esp_backtrace::Backtrace;
use esp_hal::{rtc_cntl::SocResetReason, system::reset_reason};
use heapless::String;

use crate::VERSIUNE;

const CAPACITATE: usize = 512;

// RTC memory survives a software reset (not a power cut), and writing it from a
// panic handler is far safer than writing flash.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut BUFFER: [u8; CAPACITATE] = [0; CAPACITATE];
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut LUNGIME: u32 = 0;
/// The version that was running before this boot, for resets without a panic.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut ULTIMA_VERSIUNE: u32 = 0;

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
        // SAFETY: only the panic handler writes, on the single core in use.
        unsafe {
            let inceput = LUNGIME as usize;
            let n = text.len().min(CAPACITATE - inceput);
            let destinatie = (&raw mut BUFFER).cast::<u8>().add(inceput);
            destinatie.copy_from_nonoverlapping(text.as_ptr(), n);
            LUNGIME += n as u32;
        }
        Ok(())
    }
}

pub fn salveaza_si_reporneste(info: &PanicInfo) -> ! {
    log::error!("{info}");
    // SAFETY: nothing else runs once we are panicking.
    unsafe { LUNGIME = 0 };
    // Which firmware crashed: after a rollback another one reads the report.
    // The backtrace next: an exception message alone can fill the buffer.
    let _ = write!(Scriitor, "fw {VERSIUNE} backtrace:");
    for frame in Backtrace::capture().frames() {
        let _ = write!(Scriitor, " {:#x}", frame.program_counter());
    }
    let _ = write!(Scriitor, "\n{info}");
    esp_hal::system::software_reset()
}

/// A watchdawg that could not run its interrupt resets without a panic, so write
/// that report now. Call once, early in `main`.
pub fn noteaza_resetarea() {
    use SocResetReason::*;

    // SAFETY: main runs alone this early, apart from a panic that never returns.
    let anterioara = unsafe { ULTIMA_VERSIUNE };
    unsafe { ULTIMA_VERSIUNE = VERSIUNE };
    if let Some(motiv @ (CoreMwdt0 | CoreMwdt1 | CoreRtcWdt | CpuMwdt0 | Cpu0RtcWdt | SysRtcWdt)) =
        reset_reason()
    {
        // SAFETY: as above.
        unsafe { LUNGIME = 0 };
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
    // SAFETY: the only other writer is the panic handler, which never returns.
    unsafe { LUNGIME = 0 };
}

fn raport() -> Option<String<CAPACITATE>> {
    // SAFETY: the only writers are `noteaza_resetarea`, which ran before, and the
    // panic handler, which never returns.
    let (buffer, lungime) = unsafe { ((&raw const BUFFER).read(), LUNGIME as usize) };
    let bytes = buffer.get(..lungime).filter(|bytes| !bytes.is_empty())?;
    // Truncation can split a multi-byte character.
    let valid = match core::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(err) => core::str::from_utf8(&bytes[..err.valid_up_to()]).ok()?,
    };
    String::try_from(valid).ok()
}
