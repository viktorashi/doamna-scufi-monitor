use embedded_storage::nor_flash::ReadNorFlash;
use esp_bootloader_esp_idf::partitions::PartitionEntry;
use esp_hal::{
    Blocking,
    flash::Flash,
    peripherals::{ADC1, I2S0, RNG},
    rng::{Trng, TrngSource},
};
use x25519_dalek::{PublicKey, StaticSecret};

use crate::cfg_layout::{CHEIE_ESP, CHEIE_SEMNARE, SECTOR};

#[derive(Clone, Copy)]
pub struct Chei {
    pub secret: [u8; 32],
    /// Missing until `mise run cheie-semnare` has run.
    pub semnare_public: Option<[u8; 32]>,
}

impl Chei {
    /// Short public name of this board, from its public key.
    pub fn placa(&self) -> [u8; 4] {
        let publica = PublicKey::from(&StaticSecret::from(self.secret));
        let [a, b, c, d, ..] = publica.to_bytes();
        [a, b, c, d]
    }
}

/// Generates the config decryption key on first boot and prints the public keys.
/// Failures are only logged: the buttons must work without any keys.
pub fn pregateste_chei(
    flash: &mut Flash<'_, Blocking>,
    partition: PartitionEntry,
    rng: RNG<'_>,
    adc: ADC1<'_>,
    i2s: I2S0<'_>,
) -> Option<Chei> {
    let Ok(mut cfg) = partition.as_flash_region(flash) else {
        log::error!("Chei: partitia cfg nu poate fi accesata");
        return None;
    };

    let secret = match citeste(&mut cfg, CHEIE_ESP, b"SCK1") {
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
                .erase(CHEIE_ESP, CHEIE_ESP + SECTOR)
                .and_then(|()| cfg.write(CHEIE_ESP + 4, &secret))
                .and_then(|()| cfg.write(CHEIE_ESP, b"SCK1"));
            if scris.is_err() {
                log::error!("Chei: nu pot salva cheia ESP");
                return None;
            }
            secret
        }
    };
    let semnare = citeste(&mut cfg, CHEIE_SEMNARE, b"SCS1");

    // Not logged: the mise task reads this, and it is not an error to report.
    let publica = PublicKey::from(&StaticSecret::from(secret));
    esp_println::println!("CHEIE_PUBLICA_ESP={}", Hex(publica.as_bytes()));
    match semnare {
        Some(cheie) => esp_println::println!("CHEIE_PUBLICA_SEMNARE={}", Hex(&cheie)),
        None => esp_println::println!("CHEIE_PUBLICA_SEMNARE=lipsa"),
    }
    Some(Chei {
        secret,
        semnare_public: semnare,
    })
}

fn citeste(cfg: &mut impl ReadNorFlash, adresa: u32, marca: &[u8; 4]) -> Option<[u8; 32]> {
    let mut date = [0; 4 + 32];
    cfg.read(adresa, &mut date).ok()?;
    date.strip_prefix(marca)?.try_into().ok()
}

struct Hex<'a>(&'a [u8]);

impl core::fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}
