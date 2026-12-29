use embassy_embedded_hal::adapter::BlockingAsync;
use esp_bootloader_esp_idf::partitions::{FlashRegion, PartitionEntry};
use esp_hal::{Blocking, flash::Flash};
use sequential_storage::{
    cache::{Cache, Uncached},
    map::{MapConfig, MapStorage},
};

use crate::{Pozitie, flash::FlashPartajat};

const POZITIE_KEY: u8 = 0;

type PozitieMap<'a> = MapStorage<
    u8,
    BlockingAsync<FlashRegion<'a, 'static>>,
    Cache<Uncached, Uncached, Uncached, u8>,
>;

pub(crate) struct PozitieStorage {
    flash: &'static FlashPartajat,
    partition: PartitionEntry,
}

// The map borrows flash, so create it for the duration of each operation.
// An uncached map can safely be recreated; it scans the existing records.
fn map<'a>(
    partition: &'a PartitionEntry,
    flash: &'a mut Flash<'static, Blocking>,
) -> PozitieMap<'a> {
    let len = partition.len();
    let region = partition
        .as_flash_region(flash)
        .expect("nvs partition cannot be accessed as plaintext");
    MapStorage::new(
        BlockingAsync::new(region),
        MapConfig::new(0..len),
        Cache::new_uncached(),
    )
}

impl PozitieStorage {
    pub(crate) fn new(flash: &'static FlashPartajat, partition: PartitionEntry) -> Self {
        Self { flash, partition }
    }

    // Older firmware leaves foreign data in nvs, which would also make every
    // later write fail, so erase it instead of panicking.
    pub(crate) async fn read_last_pozitie(&mut self) -> Option<Pozitie> {
        let mut buffer = [0u8; 16];
        let mut flash = self.flash.lock().await;
        match map(&self.partition, &mut flash)
            .fetch_item::<Pozitie>(&mut buffer, &POZITIE_KEY)
            .await
        {
            Ok(pozitie) => {
                log::debug!("Poziția precedentă: {pozitie:?}");
                pozitie
            }
            Err(err) => {
                log::warn!("Cannot read saved position ({err:?}); erasing nvs partition");
                map(&self.partition, &mut flash)
                    .erase_all()
                    .await
                    .expect("cannot erase nvs partition");
                None
            }
        }
    }

    pub(crate) async fn save_to_flash(&mut self, pozitie: Pozitie) {
        let mut buffer = [0u8; 16];
        let mut flash = self.flash.lock().await;
        map(&self.partition, &mut flash)
            .store_item(&mut buffer, &POZITIE_KEY, &pozitie)
            .await
            .expect("cannot save position");
        log::info!("Pozitie salvata: {:?}", pozitie);
    }
}
