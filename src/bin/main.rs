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
use embassy_futures::join::join;
use embassy_time::{Duration, with_timeout};
use esp_backtrace as _;
use esp_hal::{
    clock::CpuClock,
    gpio::{Input, InputConfig, Pull},
    timer::timg::TimerGroup,
};
use log;

extern crate alloc;

// This creates a default app-descriptor required by the esp-idf bootloader.
// For more information see: <https://docs.espressif.com/projects/esp-idf/en/stable/esp32/api-reference/system/app_image_format.html#application-description>
esp_bootloader_esp_idf::esp_app_desc!();

#[allow(
    clippy::large_stack_frames,
    reason = "it's not unusual to allocate larger buffers etc. in main"
)]
#[esp_rtos::main]
async fn main(spawner: Spawner) -> ! {
    let config = esp_hal::Config::default().with_cpu_clock(CpuClock::max());
    let peripherals = esp_hal::init(config);

    // Keep the logger active in release too so esp-backtrace can emit panic
    // reports. `release_max_level_error` removes lower-level log calls there.
    esp_log::init_uart!(peripherals);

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

    //TODO: Butonul de BOOT
    // schimba cu unde o sa fie presul efectiv, asta e doar buton de test
    // alea reale sunt cam (ex. GPIO4, GPIO18, GPIO21, GPIO27)
    let pin_pres = peripherals.GPIO0;
    let pin_buton_sos = peripherals.GPIO18;

    let butoane_config = InputConfig::default().with_pull(Pull::Up);

    let buton_pres = Input::new(pin_pres, butoane_config);
    let buton_sos = Input::new(pin_buton_sos, butoane_config);

    let mut presul = Pres::new(buton_pres);

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);
    log::info!("Embassy initialized!");

    // Choose one notifier here. ntfy_config! requires the variables at build time.
    let notifier = NtfyNotifier::start(peripherals.WIFI, spawner, ntfy_config!()).await;
    // let notifier = DebugNotifier;
    let _ = spawner; // unused with DebugNotifier

    let mut scufileasa = PozitionatorScufileasa::new(peripherals.FLASH, notifier).await;
    let mut butonul_sos = ButonSOS::new(buton_sos, notifier);

    let timp_prea_mult_pe_pres_sec = 5;
    let bucla_pres = async {
        loop {
            match scufileasa.pozitie() {
                Pozitie::Liber => {
                    presul.wait_closed().await;
                    scufileasa.set_position(Pozitie::PusaPePres).await;
                }
                Pozitie::PusaPePres => {
                    match with_timeout(
                        Duration::from_secs(timp_prea_mult_pe_pres_sec),
                        presul.wait_open(),
                    )
                    .await
                    {
                        Ok(()) => scufileasa.set_position(Pozitie::Liber).await,
                        Err(_) => scufileasa.set_position(Pozitie::PusaPePresMaiMult).await,
                    }
                }
                Pozitie::PusaPePresMaiMult => {
                    presul.wait_open().await;
                    scufileasa.set_position(Pozitie::Liber).await;
                }
            }
        }
    };

    join(bucla_pres, butonul_sos.run()).await.0
}
