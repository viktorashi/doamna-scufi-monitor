#![no_std]

mod pres;
pub use pres::Pres;
mod http;
mod network;
mod ntfy;
mod ntfy_probe;
pub mod ntfy_sdk;
mod outbox;
mod retry_after;
pub use ntfy::{NtfyConfig, NtfyNotifier};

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
    map::{MapConfig, MapStorage, SerializationError, Value},
};

const POZITIE_KEY: u8 = 0;

type PozitieMap<'a, 'd> =
    MapStorage<u8, BlockingAsync<FlashRegion<'a, 'd>>, Cache<Uncached, Uncached, Uncached, u8>>;

struct PozitieStorage<'d> {
    flash: Flash<'d, Blocking>,
    partition: PartitionEntry,
}

impl<'d> PozitieStorage<'d> {
    fn new(peripheral: FLASH<'d>) -> Self {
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
    async fn read_last_pozitie(&mut self) -> Option<Pozitie> {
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

    async fn save_to_flash(&mut self, pozitie: Pozitie) {
        let mut buffer = [0u8; 16];
        self.map()
            .store_item(&mut buffer, &POZITIE_KEY, &pozitie)
            .await
            .expect("cannot save position");
        log::info!("Pozitie salvata: {:?}", pozitie);
    }
}

pub trait Notifier {
    fn notify(&mut self, pozitie: Pozitie) -> impl core::future::Future<Output = ()>;
}

pub struct DebugNotifier;

impl Notifier for DebugNotifier {
    async fn notify(&mut self, pozitie: Pozitie) {
        match pozitie.severitate() {
            Severitate::Info => log::debug!("{}", pozitie.mesaj()),
            Severitate::Atentie => log::warn!("{}", pozitie.mesaj()),
            Severitate::Urgent => log::error!("{}", pozitie.mesaj()),
        }
    }
}

pub struct PozitionatorScufileasa<'d, N: Notifier> {
    pozitie: Pozitie,
    storage: PozitieStorage<'d>,
    notifier: N,
}

impl<'d, N: Notifier> PozitionatorScufileasa<'d, N> {
    pub async fn new(peripheral: FLASH<'d>, notifier: N) -> Self {
        let mut storage = PozitieStorage::new(peripheral);
        let pozitie = storage.read_last_pozitie().await.unwrap_or_default();
        Self {
            pozitie,
            storage,
            notifier,
        }
    }

    pub fn pozitie(&self) -> Pozitie {
        self.pozitie
    }

    pub async fn set_position(&mut self, new_position: Pozitie) {
        if self.pozitie == new_position {
            return;
        }
        self.notifier.notify(new_position).await;
        self.pozitie = new_position;
        self.storage.save_to_flash(new_position).await;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Severitate {
    Info,
    Atentie,
    Urgent,
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Pozitie {
    #[default]
    Liber,
    PusaPePres,
    PusaPePresMaiMult,
}

impl<'a> Value<'a> for Pozitie {
    fn serialize_into(&self, buffer: &mut [u8]) -> Result<usize, SerializationError> {
        <u8 as Value>::serialize_into(&self.to_stored(), buffer)
    }

    fn deserialize_from(buffer: &'a [u8]) -> Result<(Self, usize), SerializationError> {
        let (value, size) = <u8 as Value>::deserialize_from(buffer)?;
        let pozitie = Self::from_stored(value).ok_or(SerializationError::InvalidFormat)?;
        Ok((pozitie, size))
    }
}

impl Pozitie {
    pub const fn mesaj(self) -> &'static str {
        match self {
            Self::Liber => "Presul e liber",
            Self::PusaPePres => "Doamna Scufi a pus picioarele pe preș",
            Self::PusaPePresMaiMult => "BĂĂ VEZI stă Doamna Scufi pe preș de ceva timpp",
        }
    }

    pub const fn severitate(self) -> Severitate {
        match self {
            Self::Liber => Severitate::Info,
            Self::PusaPePres => Severitate::Atentie,
            Self::PusaPePresMaiMult => Severitate::Urgent,
        }
    }

    pub const fn to_stored(self) -> u8 {
        match self {
            Self::Liber => 0,
            Self::PusaPePres => 1,
            Self::PusaPePresMaiMult => 2,
        }
    }

    pub const fn from_stored(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Liber),
            1 => Some(Self::PusaPePres),
            2 => Some(Self::PusaPePresMaiMult),
            _ => None,
        }
    }
}
