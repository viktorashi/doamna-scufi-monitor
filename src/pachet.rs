//! Signed formats shared by the firmware, the host tool (`unelte/`) and its tests.
//!
//! Config: `SCF1 | version u64 | ephemeral X25519 key | length u16 | ciphertext | tag | signature`
//! Manifest: `SCW1 | version u32 | size u32 | SHA-256 of the firmware | signature`

use chacha20poly1305::{AeadInOut, ChaCha20Poly1305, KeyInit, Nonce, Tag};
use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use heapless::String;
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

const MARCA_CONFIG: &[u8; 4] = b"SCF1";
const MARCA_MANIFEST: &[u8; 4] = b"SCW1";
const ANTET: usize = 4 + 8 + 32 + 2;
const TAG: usize = 16;
const SEMNATURA: usize = 64;
pub const PLIC_MAX: usize = 512;
pub const MANIFEST: usize = 4 + 4 + 4 + 32 + SEMNATURA;

#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub ssid: String<32>,
    pub parola: String<64>,
    pub ntfy: String<200>,
    /// Empty without telemetry.
    pub sentry: String<128>,
}

impl Config {
    /// `None` if a field is too long or the topic URL is not `http://host/topic`.
    pub fn noua(ssid: &str, parola: &str, ntfy: &str, sentry: &str) -> Option<Self> {
        if !(sentry.is_empty() || sentry.starts_with("https://")) || sentry.contains('\0') {
            return None;
        }
        let (host, topic) = ntfy.strip_prefix("http://")?.split_once('/')?;
        let host_ok = !host.is_empty()
            && host
                .bytes()
                .all(|c| c.is_ascii_graphic() && c != b'?' && c != b'#');
        let topic_ok = (1..=64).contains(&topic.len())
            && topic
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-');
        if !host_ok || !topic_ok || ssid.is_empty() || ssid.contains('\0') || parola.contains('\0')
        {
            return None;
        }
        Some(Self {
            ssid: ssid.try_into().ok()?,
            parola: parola.try_into().ok()?,
            ntfy: ntfy.try_into().ok()?,
            sentry: sentry.try_into().ok()?,
        })
    }
}

// The ephemeral key makes every derived key unique, so a zero nonce is safe.
fn cifru(comun: &[u8], efemera: &[u8], destinatar: &[u8]) -> ChaCha20Poly1305 {
    let cheie = Sha256::new()
        .chain_update(b"scufi-config-v1")
        .chain_update(comun)
        .chain_update(efemera)
        .chain_update(destinatar)
        .finalize();
    ChaCha20Poly1305::new(&cheie)
}

/// Encrypt for the ESP and sign. Returns the envelope length.
#[allow(dead_code, reason = "only the host tool seals")]
pub fn sigileaza_config(
    plic: &mut [u8; PLIC_MAX],
    versiune: u64,
    config: &Config,
    esp: &[u8; 32],
    semnare: &SigningKey,
    efemera: [u8; 32],
) -> Option<usize> {
    let efemera = StaticSecret::from(efemera);
    let publica = PublicKey::from(&efemera);
    let comun = efemera.diffie_hellman(&PublicKey::from(*esp));

    let parti = [
        &config.ssid[..],
        &config.parola[..],
        &config.ntfy[..],
        &config.sentry[..],
    ];
    let text: usize = parti.iter().map(|parte| parte.len() + 1).sum();
    if ANTET + text + TAG + SEMNATURA > PLIC_MAX {
        return None;
    }
    let mut capat = ANTET;
    for (index, parte) in parti.iter().enumerate() {
        if index > 0 {
            plic[capat] = 0;
            capat += 1;
        }
        plic[capat..capat + parte.len()].copy_from_slice(parte.as_bytes());
        capat += parte.len();
    }
    let lungime = u16::try_from(capat - ANTET).ok()?;
    plic[..4].copy_from_slice(MARCA_CONFIG);
    plic[4..12].copy_from_slice(&versiune.to_le_bytes());
    plic[12..44].copy_from_slice(publica.as_bytes());
    plic[44..ANTET].copy_from_slice(&lungime.to_le_bytes());

    let (antet, rest) = plic.split_at_mut(ANTET);
    let tag = cifru(comun.as_bytes(), publica.as_bytes(), esp)
        .encrypt_inout_detached(
            &Nonce::default(),
            antet,
            (&mut rest[..capat - ANTET]).into(),
        )
        .ok()?;
    plic[capat..capat + TAG].copy_from_slice(&tag);
    capat += TAG;
    let semnatura = semnare.sign(&plic[..capat]);
    plic[capat..capat + SEMNATURA].copy_from_slice(&semnatura.to_bytes());
    Some(capat + SEMNATURA)
}

/// Verify the signature, then decrypt. Trailing bytes (erased flash) are ignored.
pub fn deschide_config(
    date: &[u8],
    secret: &[u8; 32],
    semnare: &[u8; 32],
) -> Option<(u64, Config)> {
    if date.get(..4)? != MARCA_CONFIG {
        return None;
    }
    let versiune = u64::from_le_bytes(date.get(4..12)?.try_into().ok()?);
    let efemera: [u8; 32] = date.get(12..44)?.try_into().ok()?;
    let lungime = usize::from(u16::from_le_bytes(date.get(44..ANTET)?.try_into().ok()?));
    let capat = ANTET + lungime;
    let semnat = date.get(..capat + TAG)?;
    verifica(
        semnat,
        date.get(capat + TAG..capat + TAG + SEMNATURA)?,
        semnare,
    )?;

    let mut text = [0; PLIC_MAX];
    let text = text.get_mut(..lungime)?;
    text.copy_from_slice(&date[ANTET..capat]);
    let secret = StaticSecret::from(*secret);
    let comun = secret.diffie_hellman(&PublicKey::from(efemera));
    cifru(
        comun.as_bytes(),
        &efemera,
        PublicKey::from(&secret).as_bytes(),
    )
    .decrypt_inout_detached(
        &Nonce::default(),
        &date[..ANTET],
        (&mut *text).into(),
        &Tag::try_from(&date[capat..capat + TAG]).ok()?,
    )
    .ok()?;

    let mut parti = core::str::from_utf8(text).ok()?.split('\0');
    // Configs sealed before telemetry have no fourth part.
    let config = Config::noua(
        parti.next()?,
        parti.next()?,
        parti.next()?,
        parti.next().unwrap_or_default(),
    )?;
    Some((versiune, config))
}

fn verifica(date: &[u8], semnatura: &[u8], semnare: &[u8; 32]) -> Option<()> {
    let semnatura = Signature::from_slice(semnatura).ok()?;
    VerifyingKey::from_bytes(semnare)
        .ok()?
        .verify_strict(date, &semnatura)
        .ok()
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Manifest {
    pub versiune: u32,
    pub marime: u32,
    pub amprenta: [u8; 32],
}

impl Manifest {
    #[allow(dead_code, reason = "only the host tool seals")]
    pub fn sigileaza(&self, semnare: &SigningKey) -> [u8; MANIFEST] {
        let mut date = [0; MANIFEST];
        date[..4].copy_from_slice(MARCA_MANIFEST);
        date[4..8].copy_from_slice(&self.versiune.to_le_bytes());
        date[8..12].copy_from_slice(&self.marime.to_le_bytes());
        date[12..44].copy_from_slice(&self.amprenta);
        let semnatura = semnare.sign(&date[..44]);
        date[44..].copy_from_slice(&semnatura.to_bytes());
        date
    }

    pub fn deschide(date: &[u8], semnare: &[u8; 32]) -> Option<Self> {
        if date.len() != MANIFEST || &date[..4] != MARCA_MANIFEST {
            return None;
        }
        verifica(&date[..44], &date[44..], semnare)?;
        Some(Self {
            versiune: u32::from_le_bytes(date[4..8].try_into().ok()?),
            marime: u32::from_le_bytes(date[8..12].try_into().ok()?),
            amprenta: date[12..44].try_into().ok()?,
        })
    }
}
