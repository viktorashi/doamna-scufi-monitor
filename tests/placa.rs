//! Board acceptance test: `cargo test-esp` with one board plugged in over USB.
//! Runs on the chip; `tests/placa.sh` flashes it and reads the verdict from
//! serial. Each boot after the first checks the report of the previous hang.

#![no_std]
#![no_main]
#![feature(asm_experimental_arch)]

use core::{
    cell::Cell,
    sync::atomic::{AtomicBool, Ordering},
};

use doamna_scufileasa_proiect_esp32::*;
use embassy_executor::Spawner;
use embassy_futures::join::join3;
use embassy_time::{Duration, Timer};
use esp_hal::{
    gpio::{Input, InputConfig, Pull},
    peripherals::{ADC1, FLASH, I2S0, Peripherals, RNG, TIMG0, TIMG1, WIFI},
    timer::timg::{TimerGroup, Wdt},
};
use esp_radio::wifi::{WifiController, scan::ScanConfig};

esp_bootloader_esp_idf::esp_app_desc!();

/// What the report after each hang must contain, in the order of `blocheaza`.
const ASTEPTAT: [&str; 4] = [
    "watchdawg de task",
    "watchdawg de intreruperi",
    "CoreMwdt1",
    "SysRtcWdt",
];

/// Hangs done so far. Kept across resets, zeroed by power-on.
#[esp_hal::ram(unstable(rtc_fast, persistent))]
static mut PASUL: u32 = 0;

static RAPORT_PRIMIT: AtomicBool = AtomicBool::new(false);

fn pasul() -> usize {
    // SAFETY: single core, and only `main`'s future writes it.
    unsafe { PASUL as usize }
}

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    // Before the first hang no panic is expected.
    if pasul() == 0 {
        log::error!("TEST FAIL: {info}");
    }
    salveaza_si_reporneste(info)
}

fn verifica(ok: bool, ce: &str) {
    if ok {
        log::error!("TEST OK: {ce}");
    } else {
        log::error!("TEST FAIL: {ce}");
    }
}

/// Refuses the first delivery of every boot, to exercise the retry.
struct Verificator(Cell<bool>);

impl RaportorCrash for Verificator {
    async fn trimite(&self, raport: &str) -> Result<(), Netrimis> {
        if self.0.replace(false) {
            return Err(Netrimis);
        }
        RAPORT_PRIMIT.store(true, Ordering::Relaxed);
        let Some(asteptat) = pasul().checked_sub(1).and_then(|i| ASTEPTAT.get(i)) else {
            log::error!("TEST FAIL: raport neasteptat: {raport}");
            return Ok(());
        };
        let versiune = raport
            .strip_prefix("fw ")
            .and_then(|rest| rest.split(' ').next())
            .and_then(|numar| numar.parse().ok());
        verifica(
            versiune == Some(VERSIUNE) && raport.contains(asteptat),
            asteptat,
        );
        Ok(())
    }
}

struct Placa {
    flash: FLASH<'static>,
    rng: RNG<'static>,
    adc: ADC1<'static>,
    i2s: I2S0<'static>,
    wifi: WIFI<'static>,
    pres: Input<'static>,
    sos: Input<'static>,
}

async fn verifica_hardware(placa: Placa) {
    // Pull-ups: low means something is shorted or held down.
    verifica(placa.pres.is_high(), "pinul presului e liber");
    verifica(placa.sos.is_high(), "pinul SOS e liber");

    // Panics on a wrong partition table.
    let (flash, partitii) = porneste_flash(placa.flash);
    let chei = pregateste_chei(
        &mut *flash.lock().await,
        partitii.cfg,
        placa.rng,
        placa.adc,
        placa.i2s,
    );
    verifica(chei.is_some(), "partitii si cheia ESP");

    esp_alloc::heap_allocator!(size: 36 * 1024);
    let retele = match WifiController::new(placa.wifi, Default::default()) {
        Ok(mut radio) => radio
            .scan_async(&ScanConfig::default())
            .await
            .map_or(0, |gasite| gasite.len()),
        Err(_) => 0,
    };
    verifica(retele > 0, "radioul vede retele Wi-Fi");
}

fn blocheaza(pas: usize) {
    // SAFETY: see `pasul`.
    unsafe { PASUL = pas as u32 + 1 };
    #[allow(clippy::empty_loop, reason = "hanging is the point")]
    match pas {
        // The executor is stuck.
        0 => loop {},
        // Masks the priority 1 timer interrupt.
        1 => {
            // SAFETY: never returns, so the level needs no restoring.
            unsafe { core::arch::asm!("rsil {0}, 2", out(reg) _) };
            loop {}
        }
        // Masks everything, so only a hardware reset is left.
        2 => critical_section::with(|_| loop {}),
        // Same, without the first two layers.
        _ => {
            Wdt::<TIMG0<'static>>::new().disable();
            Wdt::<TIMG1<'static>>::new().disable();
            critical_section::with(|_| loop {})
        }
    }
}

async fn testeaza(placa: Placa) {
    let pas = pasul();
    if pas == 0 {
        verifica_hardware(placa).await;
    }
    // Long enough for the refused report to be offered again.
    Timer::after(Duration::from_secs(8)).await;
    if pas > 0 && !RAPORT_PRIMIT.load(Ordering::Relaxed) {
        log::error!("TEST FAIL: lipseste raportul pentru {}", ASTEPTAT[pas - 1]);
    } else if pas < ASTEPTAT.len() {
        blocheaza(pas);
    } else {
        log::error!("TEST PASS");
    }
}

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let peripherals: Peripherals = esp_hal::init(esp_hal::Config::default());
    let caini = da_drumu_la_caini(peripherals.RTC_TIMER, peripherals.TIMG1);
    noteaza_resetarea();
    esp_log::init_uart!(peripherals);
    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);
    esp_rtos::start(TimerGroup::new(peripherals.TIMG0).timer0);

    let (pin_pres, pin_sos) = pini!(peripherals);
    let tras_sus = InputConfig::default().with_pull(Pull::Up);
    let placa = Placa {
        flash: peripherals.FLASH,
        rng: peripherals.RNG,
        adc: peripherals.ADC1,
        i2s: peripherals.I2S0,
        wifi: peripherals.WIFI,
        pres: Input::new(pin_pres, tras_sus),
        sos: Input::new(pin_sos, tras_sus),
    };

    join3(
        raporteaza_crash(Verificator(Cell::new(true))),
        testeaza(placa),
        caini.hraneste(),
    )
    .await
    .2
}
