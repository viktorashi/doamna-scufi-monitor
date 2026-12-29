//! Persists the last position in the default `nvs` flash partition.

use embassy_embedded_hal::adapter::BlockingAsync;
use esp_bootloader_esp_idf::partitions::{
    FlashRegion, PARTITION_TABLE_MAX_LEN, PartitionEntry, read_partition_table,
};
use esp_hal::{
    Blocking,
    flash::{Config as FlashConfig, Flash},
    peripherals::FLASH,
};
use sequential_storage::{
    cache::{Cache, Uncached},
    map::{MapConfig, MapStorage},
};

use crate::Pozitie;

const POZITIE_KEY: u8 = 0;

type PozitieMap<'a, 'd> =
    MapStorage<u8, BlockingAsync<FlashRegion<'a, 'd>>, Cache<Uncached, Uncached, Uncached, u8>>;

pub(crate) struct PozitieStorage<'d> {
    flash: Flash<'d, Blocking>,
    partition: PartitionEntry,
}

impl<'d> PozitieStorage<'d> {
    pub(crate) fn new(peripheral: FLASH<'d>) -> Self {
        let mut flash =
            Flash::new(peripheral, FlashConfig::default()).expect("flash initialization failed");
        let mut table_buffer = [0; PARTITION_TABLE_MAX_LEN];
        let table = read_partition_table(&mut flash, &mut table_buffer)
            .expect("cannot read partition table");
        let partition = table
            .iter()
            .find(|entry| entry.label_as_str() == "nvs")
            .expect("missing default nvs partition");
        Self { flash, partition }
    }

    // The map borrows flash, so create it for the duration of each operation.
    // An uncached map can safely be recreated; it scans the existing records.
    fn map(&mut self) -> PozitieMap<'_, 'd> {
        let len = self.partition.len();
        let region = self
            .partition
            .as_flash_region(&mut self.flash)
            .expect("nvs partition cannot be accessed as plaintext");
        MapStorage::new(
            BlockingAsync::new(region),
            MapConfig::new(0..len),
            Cache::new_uncached(),
        )
    }

    /// Returns None when no position has been stored yet (or after resetting a
    /// partition with foreign data from an older firmware).
    pub(crate) async fn read_last_pozitie(&mut self) -> Option<Pozitie> {
        let mut buffer = [0u8; 16];
        match self
            .map()
            .fetch_item::<Pozitie>(&mut buffer, &POZITIE_KEY)
            .await
        {
            Ok(pozitie) => {
                log::debug!("Poziția precedentă: {pozitie:?}");
                pozitie
            }
            Err(err) => {
                log::warn!("Cannot read saved position ({err:?}); erasing nvs partition");
                self.map()
                    .erase_all()
                    .await
                    .expect("cannot erase nvs partition");
                None
            }
        }
    }

    pub(crate) async fn save_to_flash(&mut self, pozitie: Pozitie) {
        let mut buffer = [0u8; 16];
        self.map()
            .store_item(&mut buffer, &POZITIE_KEY, &pozitie)
            .await
            .expect("cannot save position");
        log::info!("Pozitie salvata: {:?}", pozitie);
    }
}
