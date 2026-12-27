#![no_std]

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

/// Owns the flash and remembers which position was last saved successfully.
/// This uses sequential-storage, not ESP-IDF NVS.
pub struct PozitieStorage<'d> {
    flash: Flash<'d, Blocking>,
    partition: PartitionEntry,
    ultima_salvata: Option<Pozitie>,
}

impl<'d> PozitieStorage<'d> {
    pub fn new(peripheral: FLASH<'d>) -> Self {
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
        Self {
            flash,
            partition,
            ultima_salvata: None,
        }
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
    pub async fn read_last_pozitie(&mut self) -> Option<Pozitie> {
        let mut buffer = [0u8; 16];
        let saved = self
            .map()
            .fetch_item::<Pozitie>(&mut buffer, &POZITIE_KEY)
            .await
            .expect("cannot read saved position");
        self.ultima_salvata = saved;
        saved
    }

    /// Write only if the position differs from the last successful read/write.
    pub async fn save_to_flash_if_new(&mut self, pozitie: &Pozitie) {
        if self.ultima_salvata.as_ref() == Some(pozitie) {
            return;
        }
        let mut buffer = [0u8; 16];
        self.map()
            .store_item(&mut buffer, &POZITIE_KEY, pozitie)
            .await
            .expect("cannot save position");
        self.ultima_salvata = Some(*pozitie);
        log::info!("Pozitie salvata: {:?}", pozitie);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pozitie {
    InPat,
    InPicioare,
}

// Keep the on-flash format compatible: InPat = 0, InPicioare = 1.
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
    pub fn switch(&mut self) {
        if *self == Self::InPat {
            *self = Self::InPicioare;
            log::error!("BAA VEZI s-a ridicat Scufileasa in picioare");
        } else {
            *self = Self::InPat;
            log::debug!("Scufileasa e {:#?}", self);
        }
    }

    // Explicit encoding: Rust enum layout is not a storage format.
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

// #[esp_hal::handler]
//TODO: de unde naiba tin eu minte si iau inapoi state that's chip-wide volatil? am citit ca sunt
//gen 1000 de moduri de tinut chestii in RAM. Unele mai rapide dar care consuma mai mult, altele
//invers etcetc.
//
//
//TODO: should this be an IPC or software interrupt?
// fn handle_preș_inchis(pozitie_scufileasa: Pozitie, buton_preș: Input) -> ! {
//     if pozitie_scufileasa == Pozizitie::InPat {
//         pozitie_scufileasa.switch()
//     } else {
//         // # gen pana se ridica inapoi in pat
//         buton_preș.wait_for_high().await;
//         pozitie_scufileasa.switch()
//     }
// }
//
//
// handlePreșInchis(
// 	if scufleasa == Pozizitie::InPat{
// 		scufileasa.switch()
// 	}
// 	else
// 	{
// 		# gen pana se ridica inapoi in pat
// 		await PreșDeschis()
// 		scufileasa.switch()
// 	}
// )
