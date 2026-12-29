//! Offsets inside the `cfg` partition, one sector per item so that writing one
//! never erases another. OTA does not touch this partition. The mise tasks use
//! the same numbers.

pub const SECTOR: u32 = 0x1000;
/// Written by `mise run cheie-semnare`.
pub const CHEIE_SEMNARE: u32 = 0x0000;
pub const CHEIE_ESP: u32 = 0x1000;
/// Two config slots, so a power cut while writing one leaves the other.
pub const CONFIG: [u32; 2] = [0x2000, 0x3000];
/// How many times the latest update was activated, so a broken one is given up.
pub const INCERCARI_OTA: u32 = 0x4000;
