use embassy_time::{Duration, with_timeout};
use esp_bootloader_esp_idf::partitions::PartitionEntry;

use crate::{Eveniment, FlashPartajat, Notifier, Pozitie, Pres, storage::PozitieStorage};

pub struct PozitionatorScufileasa<N: Notifier> {
    pozitie: Pozitie,
    storage: PozitieStorage,
    notifier: N,
}
const TIMP_PREA_MULT: Duration = Duration::from_secs(5);

impl<N: Notifier> PozitionatorScufileasa<N> {
    pub async fn new(flash: &'static FlashPartajat, nvs: PartitionEntry, notifier: N) -> Self {
        let mut storage = PozitieStorage::new(flash, nvs);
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

    pub async fn run(mut self, mut presul: Pres<'_>) -> ! {
        loop {
            match self.pozitie {
                Pozitie::Liber => {
                    presul.wait_closed().await;
                    self.set_position(Pozitie::PusaPePres).await;
                }
                Pozitie::PusaPePres => {
                    match with_timeout(TIMP_PREA_MULT, presul.wait_open()).await {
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
        if new_position != Pozitie::Liber {
            self.notifier.notify(Eveniment::Pozitie(new_position)).await;
        }
        self.storage.save_to_flash(new_position).await;
        self.pozitie = new_position;
    }
}
