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

use doamna_scufileasa_proiect_esp32::{Pozitie::StationaraLangaPat, *};
use embassy_executor::Spawner;
use embassy_time::{Duration, try_with_timeout};
use esp_backtrace as _;
use esp_hal::{
    clock::CpuClock,
    dma::DmaRxInterrupt::SuccessfulEof,
    gpio::{Input, InputConfig, Pull},
    timer::timg::TimerGroup,
};
use log::info;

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

    let pin_pres = peripherals.GPIO3;
    let pres_config = InputConfig::default().with_pull(Pull::Up);
    let buton_pres = Input::new(pin_pres, pres_config);
    let holup_ms = 30;
    let mut presul = Pres::new(buton_pres, Duration::from_millis(holup_ms));

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);
    info!("Embassy initialized!");

    // Choose one notifier here. ntfy_config! requires the variables at build time.
    let _ = spawner; // DebugNotifier does not spawn tasks.
    let notifier = NtfyNotifier::start(peripherals.WIFI, spawner, ntfy_config!()).await;
    // let notifier = DebugNotifier;
    let mut scufileasa = PozitionatorScufileasa::new(peripherals.FLASH, notifier).await;

    loop {
        match scufileasa.pozitie() {
            Pozitie::InPat => {
                presul.wait_closed().await;
                // as soon as she steps down
                scufileasa.set_position(Pozitie::StationaraLangaPat).await
            }
            Pozitie::PlecataDeLangaPat => {
                presul.wait_closed().await;
                // pana se ridica inapoi sus in pat
                match try_with_timeout(Duration::from_secs(30), pres.wait_open()).await {
                    Ok(_) => scufileasa.set_position(Pozitie::InPat).await,
                    Err(_) => {
                        scufileasa.set_position(Pozitie::StationaraLangaPat).await;
                        wait_closed_true_open_if_false = false
                    }
                }
            }
            Pozitie::StationaraLangaPat => {
                presul.wait_open().await;
                scufileasa.set_position(Pozitie::InPat).await
            }
        }
    }
}
