//! The one task that talks to the outside over TLS, so only one session needs
//! memory at a time: first the updates, then telemetry.

use alloc::string::String;
use core::fmt::Write;

use crate::{
    Descarcator, Stare,
    actualizare::{actualizeaza, arata_ca_merge},
    proba, telemetrie,
};

#[embassy_executor::task]
pub async fn cloud(
    mut descarcator: Descarcator,
    stare: Stare,
    dsn: Option<&'static str>,
    inainte: &'static str,
    in_proba: bool,
) {
    // Nothing is installed during probation: it would overwrite the fallback.
    if in_proba {
        arata_ca_merge(&mut descarcator, stare).await;
        proba::TRECUTA.wait().await;
    }
    actualizeaza(&mut descarcator, stare).await;
    let Some(dsn) = dsn else { return };
    let mut placa = String::new();
    for byte in stare.chei_crypto.placa() {
        let _ = write!(placa, "{byte:02x}");
    }
    telemetrie::ruleaza(descarcator, dsn, placa, inainte).await;
}
