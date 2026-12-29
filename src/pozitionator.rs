//! The pressure plate state machine.

use embassy_time::{Duration, with_timeout};
use esp_hal::peripherals::FLASH;

use crate::{Eveniment, Notifier, Pozitie, Pres, storage::PozitieStorage};

pub struct PozitionatorScufileasa<'d, N: Notifier> {
    pozitie: Pozitie,
    storage: PozitieStorage<'d>,
    notifier: N,
}

impl<'d, N: Notifier> PozitionatorScufileasa<'d, N> {
    pub async fn new(peripheral: FLASH<'d>, notifier: N) -> Self {
        let mut storage = PozitieStorage::new(peripheral);
        let pozitie = storage.read_last_pozitie().await.unwrap_or_default();
        Self {
            pozitie,
            storage,
            notifier,
        }
    }

    pub fn pozitie(&self) -> Pozitie {
        self.pozitie
    }

    /// Follow the pressure plate forever, saving and notifying every change.
    pub async fn run(mut self, mut presul: Pres<'_>, timp_prea_mult: Duration) -> ! {
        loop {
            match self.pozitie {
                Pozitie::Liber => {
                    presul.wait_closed().await;
                    self.set_position(Pozitie::PusaPePres).await;
                }
                Pozitie::PusaPePres => {
                    match with_timeout(timp_prea_mult, presul.wait_open()).await {
                        Ok(()) => self.set_position(Pozitie::Liber).await,
                        Err(_) => self.set_position(Pozitie::PusaPePresMaiMult).await,
                    }
                }
                Pozitie::PusaPePresMaiMult => {
                    presul.wait_open().await;
                    self.set_position(Pozitie::Liber).await;
                }
            }
        }
    }

    pub async fn set_position(&mut self, new_position: Pozitie) {
        if self.pozitie == new_position {
            return;
        }
        self.notifier.notify(Eveniment::Pozitie(new_position)).await;
        self.pozitie = new_position;
        self.storage.save_to_flash(new_position).await;
    }
}
