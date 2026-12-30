use alloc::{boxed::Box, vec};

use embassy_sync::{blocking_mutex::raw::NoopRawMutex, mutex::Mutex};
use esp_bootloader_esp_idf::partitions::{
    Error, PARTITION_TABLE_MAX_LEN, PartitionEntry, read_partition_table,
};
use esp_hal::{
    Blocking,
    flash::{Config as FlashConfig, Flash},
    peripherals::FLASH,
};
use static_cell::StaticCell;

use crate::{
    cfg_layout::{CONFIG, INCERCARI_OTA, SECTOR},
    chei_crypto::Chei,
    ota,
    pachet::{Config, PLIC_MAX, deschide_config},
};

/// Starts the record at `INCERCARI_OTA`: marker, firmware version, attempts.
const MARCA_INCERCARI: &[u8; 4] = b"SCT1";

/// One driver for everyone who writes flash: position, keys, config and OTA.
pub type FlashPartajat = Mutex<NoopRawMutex, Flash<'static, Blocking>>;

#[derive(Clone, Copy)]
pub struct Partitii {
    pub nvs: PartitionEntry,
    pub cfg: PartitionEntry,
    /// `ota_0` and `ota_1`.
    pub ota: [PartitionEntry; 2],
}

impl Partitii {
    /// Both config slots, `None` for one that is empty or does not verify.
    pub fn configuri(
        &self,
        flash: &mut Flash<'_, Blocking>,
        chei: &Chei,
        semnare: &[u8; 32],
    ) -> [Option<(u64, Config)>; 2] {
        let Ok(mut cfg) = self.cfg.as_flash_region(flash) else {
            return [None, None];
        };
        CONFIG.map(|adresa| {
            let mut plic = [0; PLIC_MAX];
            cfg.read(adresa, &mut plic).ok()?;
            deschide_config(&plic, &chei.secret, semnare)
        })
    }

    /// Stores a sealed config over the oldest slot.
    pub fn salveaza_config(
        &self,
        flash: &mut Flash<'_, Blocking>,
        chei: &Chei,
        semnare: &[u8; 32],
        plic: &[u8],
    ) -> Result<(), Error> {
        let [prima, a_doua] = self
            .configuri(flash, chei, semnare)
            .map(|slot| slot.map(|(versiune, _)| versiune));
        let tinta = CONFIG[usize::from(a_doua < prima)];
        // Flash writes are whole words.
        let mut date = [0xff; PLIC_MAX];
        date[..plic.len()].copy_from_slice(plic);
        self.scrie_cfg(flash, tinta, &date)
    }

    /// How many times this firmware version was activated.
    pub fn incercari_ota(&self, flash: &mut Flash<'_, Blocking>, versiune: u32) -> u32 {
        let mut date = [0; 12];
        let citit = self
            .cfg
            .as_flash_region(flash)
            .is_ok_and(|mut cfg| cfg.read(INCERCARI_OTA, &mut date).is_ok());
        if citit && date[..4] == *MARCA_INCERCARI && date[4..8] == versiune.to_le_bytes() {
            u32::from_le_bytes([date[8], date[9], date[10], date[11]])
        } else {
            0
        }
    }

    /// Boots the freshly written slot next. Counts the attempt first: the new
    /// image might never come back here.
    pub fn activeaza_firmware(
        &self,
        flash: &mut Flash<'_, Blocking>,
        versiune: u32,
    ) -> Result<(), Error> {
        let incercari = self.incercari_ota(flash, versiune) + 1;
        let mut inregistrare = [0; 12];
        inregistrare[..4].copy_from_slice(MARCA_INCERCARI);
        inregistrare[4..8].copy_from_slice(&versiune.to_le_bytes());
        inregistrare[8..].copy_from_slice(&incercari.to_le_bytes());
        self.scrie_cfg(flash, INCERCARI_OTA, &inregistrare)?;
        ota::activeaza(flash)
    }

    /// Replaces one item of the `cfg` partition.
    fn scrie_cfg(
        &self,
        flash: &mut Flash<'_, Blocking>,
        adresa: u32,
        date: &[u8],
    ) -> Result<(), Error> {
        let mut cfg = self.cfg.as_flash_region(flash)?;
        cfg.erase(adresa, adresa + SECTOR)?;
        cfg.write(adresa, date)
    }
}

/// Takes a firmware image in pieces of any size and writes it to the free app
/// slot, one sector at a time. The flash is locked per sector, so a button press
/// is saved without waiting for the whole download.
pub struct ScriitorFirmware {
    flash: &'static FlashPartajat,
    partitie: PartitionEntry,
    sector: Box<[u8]>,
    plin: usize,
    scris: u32,
}

impl ScriitorFirmware {
    pub async fn nou(flash: &'static FlashPartajat, partitii: &Partitii) -> Result<Self, Error> {
        let slot = ota::slot_liber(&mut *flash.lock().await)?;
        Ok(Self {
            flash,
            partitie: partitii.ota[slot],
            sector: vec![0xff; SECTOR as usize].into_boxed_slice(),
            plin: 0,
            scris: 0,
        })
    }

    pub fn capacitate(&self) -> u32 {
        self.partitie.len()
    }

    /// Bytes taken so far.
    pub fn lungime(&self) -> u32 {
        self.scris + self.plin as u32
    }

    pub async fn adauga(&mut self, mut bucata: &[u8]) -> Result<(), Error> {
        while !bucata.is_empty() {
            let n = bucata.len().min(self.sector.len() - self.plin);
            self.sector[self.plin..self.plin + n].copy_from_slice(&bucata[..n]);
            (self.plin, bucata) = (self.plin + n, &bucata[n..]);
            if self.plin == self.sector.len() {
                self.scrie_sector().await?;
            }
        }
        Ok(())
    }

    /// Writes the last, partial sector.
    pub async fn termina(mut self) -> Result<(), Error> {
        if self.plin > 0 {
            self.sector[self.plin..].fill(0xff);
            self.scrie_sector().await?;
        }
        Ok(())
    }

    async fn scrie_sector(&mut self) -> Result<(), Error> {
        let mut flash = self.flash.lock().await;
        let mut regiune = self.partitie.as_flash_region(&mut flash)?;
        regiune.erase(self.scris, self.scris + SECTOR)?;
        regiune.write(self.scris, &self.sector)?;
        (self.scris, self.plin) = (self.scris + SECTOR, 0);
        Ok(())
    }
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
