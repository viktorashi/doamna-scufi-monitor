use embassy_sync::{blocking_mutex::raw::NoopRawMutex, mutex::Mutex};
use esp_bootloader_esp_idf::partitions::{
    PARTITION_TABLE_MAX_LEN, PartitionEntry, read_partition_table,
};
use esp_hal::{
    Blocking,
    flash::{Config as FlashConfig, Flash},
    peripherals::FLASH,
};
use static_cell::StaticCell;

/// One driver for everyone who writes flash: position, keys, config and OTA.
pub type FlashPartajat = Mutex<NoopRawMutex, Flash<'static, Blocking>>;

#[derive(Clone, Copy)]
pub struct Partitii {
    pub nvs: PartitionEntry,
    pub cfg: PartitionEntry,
    /// `ota_0` and `ota_1`.
    pub ota: [PartitionEntry; 2],
}

/// Panics on a wrong partition table, so such a firmware is rolled back.
pub fn porneste_flash(peripheral: FLASH<'static>) -> (&'static FlashPartajat, Partitii) {
    static FLASH_STATIC: StaticCell<FlashPartajat> = StaticCell::new();
    let mut flash =
        Flash::new(peripheral, FlashConfig::default()).expect("flash initialization failed");
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let table = read_partition_table(&mut flash, &mut buffer).expect("cannot read partition table");
    // Only these strings have to match the `Name` column of partitions.csv. Rust
    // names, like the `Partitii` fields, can be renamed freely.
    let gaseste = |nume| {
        table
            .iter()
            .find(|entry| entry.label_as_str() == nume)
            .expect("missing partition: flash with partitions.csv")
    };
    let partitii = Partitii {
        nvs: gaseste("nvs"),
        cfg: gaseste("cfg"),
        ota: [gaseste("ota_0"), gaseste("ota_1")],
    };
    (FLASH_STATIC.init(Mutex::new(flash)), partitii)
}
