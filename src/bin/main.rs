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
use embassy_embedded_hal::adapter::BlockingAsync;
use embassy_executor::Spawner;
use esp_backtrace as _;
use esp_bootloader_esp_idf::partitions::{PARTITION_TABLE_MAX_LEN, read_partition_table};
use esp_hal::{
    clock::CpuClock,
    flash::{Config as FlashConfig, Flash},
    gpio::{Input, InputConfig, Pull},
    timer::timg::TimerGroup,
};
use log::info;
use sequential_storage::{
    cache::Cache,
    map::{MapConfig, MapStorage},
};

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

    let pin_preș = peripherals.GPIO3;
    let preș_config = InputConfig::default().with_pull(Pull::Up);
    let mut buton_preș = Input::new(pin_preș, preș_config);

    // Only the dedicated data partition is handed to the storage library.
    let mut flash =
        Flash::new(peripherals.FLASH, FlashConfig::default()).expect("flash initialization failed");
    let mut table_buffer = [0; PARTITION_TABLE_MAX_LEN];
    let table =
        read_partition_table(&mut flash, &mut table_buffer).expect("cannot read partition table");
    let partition = table
        .iter()
        .find(|entry| entry.label_as_str() == "pozitie")
        .expect("missing pozitie partition: flash with partitions.csv");
    assert!(
        partition.raw_type() == 1
            && partition.raw_subtype() == 0x06
            && partition.offset() == 0x1f0000
            && partition.len() == 0x10000,
        "unexpected pozitie partition; refusing to write"
    );
    let region = partition
        .as_flash_region(&mut flash)
        .expect("pozitie partition cannot be accessed as plaintext");
    let mut storage = MapStorage::<u8, _, _>::new(
        BlockingAsync::new(region),
        MapConfig::new(0..0x10000),
        Cache::new_uncached(),
    );
    let mut storage_buffer = [0u8; 16];

    esp_alloc::heap_allocator!(#[esp_hal::ram(reclaimed)] size: esp_bootloader_esp_idf::RECLAIMED_MEMORY_SIZE);

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0);

    // None means first boot. An I/O error or an invalid value is not first boot.
    let saved = storage
        .fetch_item::<u8>(&mut storage_buffer, &0)
        .await
        .expect("cannot read saved position");
    let mut pozitie_scufileasa = match saved {
        Some(value) => Pozitie::from_stored(value).expect("invalid saved position"),
        None => Pozitie::default(),
    };
    let mut ultima_salvata = saved;
    info!("Embassy initialized!");

    // TODO: Spawn some tasks
    let _ = spawner;

    loop {
        buton_preș.wait_for_rising_edge().await;

        //TODO: trebuie facuta logica de debounce si ce se intampla cand se porneste prima data?
        match pozitie_scufileasa {
            Pozitie::InPat => {
                // as soon as she steps down
                pozitie_scufileasa.switch()
            }
            Pozitie::InPicioare => {
                // pana se ridica inapoi sus in pat
                buton_preș.wait_for_rising_edge().await;
                pozitie_scufileasa.switch()
            }
        }

        let value = pozitie_scufileasa.to_stored();
        if ultima_salvata != Some(value) {
            storage
                .store_item(&mut storage_buffer, &0, &value)
                .await
                .expect("cannot save position");
            ultima_salvata = Some(value);
            info!("Pozitie salvata: {:?}", pozitie_scufileasa);
        }
    }
}
