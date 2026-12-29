use core::{
    fmt::{self, Write},
    panic::PanicInfo,
};

use esp_backtrace::Backtrace;
use heapless::String;

const CAPACITATE: usize = 512;

// RTC memory survives a software reset (not a power cut), and writing it from a
// panic handler is far safer than writing flash.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut BUFFER: [u8; CAPACITATE] = [0; CAPACITATE];
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut LUNGIME: u32 = 0;

pub trait RaportorCrash {
    fn trimite(&self, raport: &str) -> impl core::future::Future<Output = ()>;
}

pub struct DebugRaportorCrash;

impl RaportorCrash for DebugRaportorCrash {
    async fn trimite(&self, raport: &str) {
        log::error!("Crash inainte de restart: {raport}");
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
    // The backtrace first: an exception message alone can fill the buffer.
    let _ = write!(Scriitor, "backtrace:");
    for frame in Backtrace::capture().frames() {
        let _ = write!(Scriitor, " {:#x}", frame.program_counter());
    }
    let _ = write!(Scriitor, "\n{info}");
    esp_hal::system::software_reset()
}

/// The report left by the previous run, returned only once.
pub fn ia_raport() -> Option<String<CAPACITATE>> {
    // SAFETY: called from main, and the only other writer never returns.
    let (buffer, lungime) = unsafe {
        let date = ((&raw const BUFFER).read(), LUNGIME as usize);
        LUNGIME = 0;
        date
    };
    let bytes = buffer.get(..lungime).filter(|bytes| !bytes.is_empty())?;
    // Truncation can split a multi-byte character.
    let valid = match core::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(err) => core::str::from_utf8(&bytes[..err.valid_up_to()]).ok()?,
    };
    String::try_from(valid).ok()
}
