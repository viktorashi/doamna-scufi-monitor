//! The logger: everything goes to serial as before. Our own lines also stay in RTC
//! memory, so a crash report shows what led up to it, and errors are queued for
//! telemetry.

use core::fmt::Write;

use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use heapless::String;
use portable_atomic::{AtomicU8, AtomicU32, Ordering::Relaxed};
use static_cell::StaticCell;

const INEL_MARIME: usize = 1536;
const LINIE: usize = 192;

#[esp_hal::ram(unstable(rtc_fast, persistent))]
static INEL: [AtomicU8; INEL_MARIME] = [const { AtomicU8::new(0) }; INEL_MARIME];
/// Bytes ever written; the position is this modulo the size.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static SCRIS: AtomicU32 = AtomicU32::new(0);

pub type Linie = String<LINIE>;

/// Errors waiting to be sent. The oldest makes way.
pub static ERORI: Channel<CriticalSectionRawMutex, Linie, 6> = Channel::new();

struct Jurnal;

impl log::Log for Jurnal {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::Level::Info
    }

    fn log(&self, record: &log::Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        esp_println::println!("{} - {}", record.level(), record.args());

        // Libraries may log network names and addresses: keep only our lines.
        let tinta = record.target();
        if !tinta.starts_with("doamna") {
            return;
        }
        let mut linie = Linie::new();
        // Truncation is fine.
        let _ = write!(Taiat(&mut linie), "{}", record.args());
        critical_section::with(|_| {
            for byte in linie.bytes().chain(*b"\n") {
                let pozitie = SCRIS.load(Relaxed);
                INEL[pozitie as usize % INEL_MARIME].store(byte, Relaxed);
                SCRIS.store(pozitie.wrapping_add(1), Relaxed);
            }
        });
        // Sending failures must not produce more things to send.
        if record.level() == log::Level::Error && !tinta.ends_with("telemetrie") {
            while ERORI.try_send(linie.clone()).is_err() {
                let _ = ERORI.try_receive();
            }
        }
    }

    fn flush(&self) {}
}

struct Taiat<'a>(&'a mut Linie);

impl Write for Taiat<'_> {
    fn write_str(&mut self, text: &str) -> core::fmt::Result {
        for c in text.chars() {
            let _ = self.0.push(c);
        }
        Ok(())
    }
}

/// Starts logging and returns the last lines from before this boot (empty after
/// a power cut). Call once.
pub fn porneste_jurnal() -> &'static str {
    static ANTERIOR: StaticCell<String<INEL_MARIME>> = StaticCell::new();
    let anterior = ANTERIOR.init(String::new());
    let scris = SCRIS.load(Relaxed) as usize;
    let mut bytes = heapless::Vec::<u8, INEL_MARIME>::new();
    for i in scris.saturating_sub(INEL_MARIME)..scris {
        let _ = bytes.push(INEL[i % INEL_MARIME].load(Relaxed));
    }
    // After wrapping, the first line is only a tail.
    let inceput = match bytes.iter().position(|&b| b == b'\n') {
        Some(i) if scris > INEL_MARIME => i + 1,
        _ => 0,
    };
    for bucata in bytes[inceput..].utf8_chunks() {
        let _ = anterior.push_str(bucata.valid());
    }
    SCRIS.store(0, Relaxed);

    static JURNAL: Jurnal = Jurnal;
    if log::set_logger(&JURNAL).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    anterior
}
