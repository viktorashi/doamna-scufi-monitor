use esp_bootloader_esp_idf::partitions::PartitionEntry;
use esp_hal::{Blocking, flash::Flash};
use heapless::Vec;
use static_cell::StaticCell;

use crate::{
    cfg_layout::CONFIG,
    chei::Chei,
    pachet::{Config, PLIC_MAX, deschide_config},
};

/// Newest first. The older one is the fallback while a password is changing.
pub type Retele = Vec<Config, 2>;

/// Every stored envelope is verified and decrypted on each boot, so nothing
/// secret is kept in plaintext.
pub fn incarca_retele(
    flash: &mut Flash<'_, Blocking>,
    partition: PartitionEntry,
    chei: Option<Chei>,
) -> &'static Retele {
    static RETELE: StaticCell<Retele> = StaticCell::new();
    let retele = RETELE.init(Retele::new());
    let Some(Chei {
        secret,
        semnare: Some(semnare),
    }) = chei
    else {
        log::error!("Config: lipsesc cheile, ruleaza task-urile cheie-*");
        return retele;
    };
    let Ok(mut cfg) = partition.as_flash_region(flash) else {
        return retele;
    };
    let mut sloturi = CONFIG.map(|adresa| {
        let mut plic = [0; PLIC_MAX];
        cfg.read(adresa, &mut plic).ok()?;
        deschide_config(&plic, &secret, &semnare)
    });
    sloturi.sort_unstable_by_key(|slot| core::cmp::Reverse(slot.as_ref().map(|(v, _)| *v)));
    for (versiune, config) in sloturi.into_iter().flatten() {
        log::info!("Config versiunea {versiune} incarcat");
        // Two slots and a capacity of two.
        let _ = retele.push(config);
    }
    if retele.is_empty() {
        log::error!("Config: niciunul valid, ruleaza `mise run config`");
    }
    retele
}
