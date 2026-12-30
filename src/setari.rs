use esp_bootloader_esp_idf::partitions::PartitionEntry;
use esp_hal::{Blocking, flash::Flash};
use heapless::Vec;
use static_cell::StaticCell;

use crate::{
    cfg_layout::CONFIG,
    chei_crypto::Chei,
    pachet::{Config, PLIC_MAX, deschide_config},
};

/// Newest first. The older one is the fallback while a password is changing.
pub type Retele = Vec<Config, 2>;

pub struct Setari {
    pub retele: &'static Retele,
    /// Version of the newest one.
    pub versiune: Option<u64>,
}

/// Every stored envelope is verified and decrypted on each boot, so nothing
/// secret is kept in plaintext.
pub fn incarca_retele(
    flash: &mut Flash<'_, Blocking>,
    partition: PartitionEntry,
    chei: Option<Chei>,
) -> Setari {
    static RETELE: StaticCell<Retele> = StaticCell::new();
    let retele = RETELE.init(Retele::new());
    let mut versiune_noua = None;
    let Some(Chei {
        secret,
        semnare_public: Some(semnare),
    }) = chei
    else {
        log::error!("Config: lipsesc cheile, ruleaza task-urile cheie-*");
        return Setari {
            retele,
            versiune: None,
        };
    };
    let Ok(mut cfg) = partition.as_flash_region(flash) else {
        return Setari {
            retele,
            versiune: None,
        };
    };
    let mut sloturi = CONFIG.map(|adresa| {
        let mut plic = [0; PLIC_MAX];
        cfg.read(adresa, &mut plic).ok()?;
        deschide_config(&plic, &secret, &semnare)
    });
    sloturi.sort_unstable_by_key(|slot| core::cmp::Reverse(slot.as_ref().map(|(v, _)| *v)));
    for (versiune, config) in sloturi.into_iter().flatten() {
        log::info!("Config versiunea {versiune} incarcat");
        versiune_noua.get_or_insert(versiune);
        // Two slots and a capacity of two.
        let _ = retele.push(config);
    }
    if retele.is_empty() {
        log::error!("Config: niciunul valid, ruleaza `mise run config`");
    }
    Setari {
        retele,
        versiune: versiune_noua,
    }
}
