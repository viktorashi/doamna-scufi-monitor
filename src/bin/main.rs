#![no_std]
#![no_main]
#![deny(
    clippy::mem_forget,
    reason = "mem::forget is generally not safe to do with esp_hal types, especially those \
    holding buffers for the duration of a data transfer."
)]
#![allow(
    renamed_and_removed_lints,
    reason = "nightly clippy renamed `large_stack_frames` to `large_unopt_stack_frames`; the old name works on both"
)]
#![deny(clippy::large_stack_frames)]

use doamna_scufileasa_proiect_esp32::*;
use embassy_executor::Spawner;
use embassy_futures::join::{join, join5};
use esp_hal::{
    clock::CpuClock,
    gpio::{Input, InputConfig, Pull},
    timer::timg::TimerGroup,
};

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[cfg(test)]
// sa treaca mai rpd testele ca nu mai suport
const CPU_CLOCK: CpuClock = CpuClock::max();

#[cfg(not(test))]
const CPU_CLOCK: CpuClock = CpuClock::_80MHz;

#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    salveaza_si_reporneste(info)
}

#[cfg(feature = "sabotaj")]
#[embassy_executor::task]
async fn sabotaj() {
    embassy_time::Timer::after(embassy_time::Duration::from_secs(20)).await;
    panic!("sabotaj");
}

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    // The box runs on mains but stays warm: the slowest clock is plenty here.
    let config = esp_hal::Config::default().with_cpu_clock(CPU_CLOCK);
    let peripherals = esp_hal::init(config);

    let caini = da_drumu_la_caini(peripherals.RTC_TIMER, peripherals.TIMG1);
    noteaza_resetarea();

    let jurnal_anterior = porneste_jurnal();

    // The following pins are used to bootstrap the chip. They are available
    // for use, but check the datasheet of the module for more information on them.
    // - GPIO0
    // - GPIO2
    // - GPIO5
    // - GPIO12
    // - GPIO15
    // These GPIO pins are in use by some feature of the module and should not be used.
    let _gpio6 = peripherals.GPIO6;
    let _gpio7 = peripherals.GPIO7;
    let _gpio8 = peripherals.GPIO8;
    let _gpio9 = peripherals.GPIO9;
    let _gpio10 = peripherals.GPIO10;
    let _gpio11 = peripherals.GPIO11;
    let _gpio16 = peripherals.GPIO16;
    let _gpio20 = peripherals.GPIO20;

    let (pin_pres, pin_buton_sos) = pini!(peripherals);

    let butoane_config = InputConfig::default().with_pull(Pull::Up);

    let buton_pres = Input::new(pin_pres, butoane_config);
    let buton_sos = Input::new(pin_buton_sos, butoane_config);

    let presul = Pres::new(buton_pres);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);
    log::info!("Embassy initialized! Firmware {VERSIUNE}");
    // For `tests/revenire.sh`.
    #[cfg(feature = "sabotaj")]
    spawner.spawn(sabotaj().expect("spawned once"));

    let (flash, partitii) = porneste_flash(peripherals.FLASH);
    let in_probation = verifica_plasa(flash).await;
    let (chei_crypto, setari) = {
        let mut flash = flash.lock().await;
        // Before Wi-Fi: the entropy source shares ADC hardware with the radio.
        let chei_crypto = pregateste_chei(
            &mut flash,
            partitii.cfg,
            peripherals.RNG,
            peripherals.ADC1,
            peripherals.I2S0,
        );
        (
            chei_crypto,
            incarca_retele(&mut flash, partitii.cfg, chei_crypto),
        )
    };

    let stack = porneste_retea(peripherals.WIFI, spawner, setari.retele);
    // Updates and telemetry need the network, not a particular notifier.
    let dsn = setari
        .retele
        .first()
        .map(|retea| retea.sentry.as_str())
        .filter(|dsn| Dsn::parse(dsn).is_some());
    let mut cu_telemetrie = false;
    if let (Some(stack), Some(chei_crypto)) = (stack, chei_crypto) {
        let config = setari.versiune.zip(setari.retele.first());
        let stare = Stare {
            flash,
            partitii,
            chei_crypto,
            config,
        };
        cu_telemetrie = dsn.is_some();
        spawner.spawn(
            cloud(
                Descarcator::new(stack),
                stare,
                dsn,
                jurnal_anterior,
                in_probation,
            )
            .expect("cloud task already running"),
        );
    }

    // Choose one notifier here.
    let notifier = stack
        .zip(setari.retele.first())
        .map(|(stack, retea)| NtfyNotifier::new(stack, &retea.ntfy));
    // let notifier = DebugNotifier;

    let scufileasa = PozitionatorScufileasa::new(flash, partitii.nvs, Coada).await;
    let butonul_sos = ButonSOS::new(buton_sos, Coada);

    join5(
        scufileasa.run(presul),
        butonul_sos.run(),
        Coada.run(notifier),
        // Without telemetry the report only goes to serial.
        join(
            async {
                if !cu_telemetrie {
                    raporteaza_crash(DebugRaportorCrash).await;
                }
            },
            dovedeste(flash, in_probation),
        ),
        caini.hraneste(),
    )
    .await
    .0
}
