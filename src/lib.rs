#![no_std]

extern crate alloc;

/// What each wired GPIO is used for.
pub struct Pini<Presiune, Sos> {
    /// Input of the pressure plate (`Pres`).
    pub placa_presiune: Presiune,
    /// Input of the SOS button (`ButonSOS`).
    pub buton_sos: Sos,
}

/// Builds [`Pini`] from the peripherals. Change the GPIOs here: the application
/// and the board test both use this.
///
/// Test setup for now (GPIO0 is the BOOT button); the real plate will likely use
/// one of GPIO4, GPIO18, GPIO21 or GPIO27.
#[macro_export]
macro_rules! pini {
    ($peripherals:ident) => {
        $crate::Pini {
            placa_presiune: $peripherals.GPIO18,
            buton_sos: $peripherals.GPIO0,
        }
    };
}

mod actualizare;
mod buton_sos;
mod cfg_layout;
mod chei_crypto;
mod cloud;
mod coada;
mod crash;
mod descarcare;
mod eveniment;
mod flash;
mod http;
mod jurnal;
mod network;
mod notifier;
mod ntfy;
pub mod ntfy_sdk_core;
mod ota;
pub mod pachet;
mod pozitie;
mod pozitionator;
mod pres;
mod proba;
mod retry_after;
mod sentry;
mod setari;
mod storage;
mod telemetrie;
mod watchdawg;

pub use actualizare::{Stare, VERSIUNE};
pub use buton_sos::ButonSOS;
pub use chei_crypto::pregateste_chei;
pub use cloud::cloud;
pub use coada::Coada;
pub use crash::{
    DebugRaportorCrash, Netrimis, RaportorCrash, noteaza_resetarea, raporteaza_crash,
    salveaza_si_reporneste,
};
pub use descarcare::Descarcator;
pub use eveniment::{Eveniment, Severitate};
pub use flash::{FlashPartajat, Partitii, porneste_flash};
pub use jurnal::porneste_jurnal;
pub use network::start as porneste_retea;
pub use notifier::{DebugNotifier, Notifier};
pub use ntfy::NtfyNotifier;
pub use pozitie::Pozitie;
pub use pozitionator::PozitionatorScufileasa;
pub use pres::Pres;
pub use proba::{dovedeste, verifica_plasa};
pub use sentry::Dsn;
pub use setari::{Retele, incarca_retele};
pub use watchdawg::{Caini, da_drumu_la_caini};
