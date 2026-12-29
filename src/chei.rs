use embedded_storage::nor_flash::ReadNorFlash;
use esp_bootloader_esp_idf::partitions::{PARTITION_TABLE_MAX_LEN, read_partition_table};
use esp_hal::{
    flash::{Config as FlashConfig, Flash},
    peripherals::{ADC1, FLASH, I2S0, RNG},
    rng::{Trng, TrngSource},
};
use x25519_dalek::{PublicKey, StaticSecret};

// Separate sectors of the `cfg` partition, so writing one key never erases the
// other. OTA does not touch this partition.
const SEMNARE: u32 = 0x0000; // written by `mise run cheie-semnare`
const ESP: u32 = 0x1000;
const SECTOR: u32 = 0x1000;
const LUNGIME: usize = 4 + 32;

/// Generates the config decryption key on first boot and prints the public keys.
/// Failures are only logged: the buttons must work without any keys.
pub fn pregateste_chei(flash: FLASH<'_>, rng: RNG<'_>, adc: ADC1<'_>, i2s: I2S0<'_>) {
    let mut flash = Flash::new(flash, FlashConfig::default()).expect("flash initialization failed");
    let mut buffer = [0; PARTITION_TABLE_MAX_LEN];
    let Ok(table) = read_partition_table(&mut flash, &mut buffer) else {
        return log::error!("Chei: nu pot citi tabela de partitii");
    };
    let Some(partition) = table.iter().find(|entry| entry.label_as_str() == "cfg") else {
        return log::error!("Chei: lipseste partitia cfg");
    };
    let Ok(mut cfg) = partition.as_flash_region(&mut flash) else {
        return log::error!("Chei: partitia cfg nu poate fi accesata");
    };

    let secret = match citeste(&mut cfg, ESP, b"SCK1") {
        Some(secret) => secret,
        None => {
            // Without the radio the RNG is only random while this source lives.
            let source = TrngSource::new(rng, adc, i2s);
            let mut secret = [0; 32];
            Trng::try_new()
                .expect("entropy source is active")
                .read(&mut secret);
            drop(source);
            // The marker goes last, so a power cut leaves no half-written key.
            let scris = cfg
                .erase(ESP, ESP + SECTOR)
                .and_then(|()| cfg.write(ESP + 4, &secret))
                .and_then(|()| cfg.write(ESP, b"SCK1"));
            if scris.is_err() {
                return log::error!("Chei: nu pot salva cheia ESP");
            }
            secret
        }
    };

    // `error` because release builds drop lower levels and the mise task reads this.
    let publica = PublicKey::from(&StaticSecret::from(secret));
    log::error!("CHEIE_PUBLICA_ESP={}", Hex(publica.as_bytes()));
    match citeste(&mut cfg, SEMNARE, b"SCS1") {
        Some(cheie) => log::error!("CHEIE_PUBLICA_SEMNARE={}", Hex(&cheie)),
        None => log::error!("CHEIE_PUBLICA_SEMNARE=lipsa"),
    }
}

fn citeste(cfg: &mut impl ReadNorFlash, adresa: u32, marca: &[u8; 4]) -> Option<[u8; 32]> {
    let mut date = [0; LUNGIME];
    cfg.read(adresa, &mut date).ok()?;
    date.strip_prefix(marca)?.try_into().ok()
}

struct Hex<'a>(&'a [u8]);

impl core::fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}
