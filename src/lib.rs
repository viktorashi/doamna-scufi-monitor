#![no_std]

mod pres;
pub use pres::Pres;
mod http;
mod network;
mod ntfy;
pub use ntfy::{NtfyConfig, NtfyNotifier};

/// Read and validate the ntfy configuration only where this macro is used.
#[macro_export]
macro_rules! ntfy_config {
    () => {{
        const CONFIG: $crate::NtfyConfig = $crate::NtfyConfig::new(
            env!("SSID", "SSID is required for NtfyNotifier"),
            env!("PASSWORD", "PASSWORD is required for NtfyNotifier"),
            env!(
                "NTFY_TOPIC_URL",
                "NTFY_TOPIC_URL is required for NtfyNotifier"
            ),
        );
        CONFIG
    }};
}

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

const PARTITION_OFFSET: u32 = 0x1f0000;
const PARTITION_SIZE: u32 = 0x10000;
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
            .find(|entry| entry.label_as_str() == "pozitie")
            .expect("missing pozitie partition: flash with partitions.csv");
        assert!(
            partition.raw_type() == 1
                && partition.raw_subtype() == 0x06
                && partition.offset() == PARTITION_OFFSET
                && partition.len() == PARTITION_SIZE,
            "unexpected pozitie partition; refusing to write"
        );
        Self { flash, partition }
    }

    // The map borrows flash, so create it for the duration of each operation.
    // An uncached map can safely be recreated; it scans the existing records.
    fn map(&mut self) -> PozitieMap<'_, 'd> {
        let region = self
            .partition
            .as_flash_region(&mut self.flash)
            .expect("pozitie partition cannot be accessed as plaintext");
        MapStorage::new(
            BlockingAsync::new(region),
            MapConfig::new(0..PARTITION_SIZE),
            Cache::new_uncached(),
        )
    }

    /// Returns None only when no position has been stored yet.
    async fn read_last_pozitie(&mut self) -> Option<Pozitie> {
        let mut buffer = [0u8; 16];
        self.map()
            .fetch_item::<Pozitie>(&mut buffer, &POZITIE_KEY)
            .await
            .expect("cannot read saved position")
    }

    async fn save_to_flash(&mut self, pozitie: &Pozitie) {
        let mut buffer = [0u8; 16];
        self.map()
            .store_item(&mut buffer, &POZITIE_KEY, pozitie)
            .await
            .expect("cannot save position");
        log::info!("Pozitie salvata: {:?}", pozitie);
    }
}

pub trait Notifier {
    fn in_pat(&mut self);
    fn in_picioare(&mut self);
}

const MESAJ_IN_PAT: &str = "Scufileasa e in pat";
const MESAJ_IN_PICIOARE: &str = "BAA VEZI s-a ridicat Scufileasa in picioare";

pub struct DebugNotifier;

impl Notifier for DebugNotifier {
    fn in_pat(&mut self) {
        log::debug!("{}", MESAJ_IN_PAT);
    }

    fn in_picioare(&mut self) {
        log::error!("{}", MESAJ_IN_PICIOARE);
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

    pub async fn switch(&mut self) {
        let urmatoarea = match self.pozitie {
            Pozitie::InPat => {
                self.notifier.in_picioare();
                Pozitie::InPicioare
            }
            Pozitie::InPicioare => {
                self.notifier.in_pat();
                Pozitie::InPat
            }
        };
        self.storage.save_to_flash(&urmatoarea).await;
        self.pozitie = urmatoarea;
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pozitie {
    InPat,
    InPicioare,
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

impl Default for Pozitie {
    fn default() -> Self {
        Self::InPat
    }
}

impl Pozitie {
    pub fn to_stored(&self) -> u8 {
        match self {
            Self::InPat => 0,
            Self::InPicioare => 1,
        }
    }

    pub fn from_stored(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::InPat),
            1 => Some(Self::InPicioare),
            _ => None,
        }
    }
}
