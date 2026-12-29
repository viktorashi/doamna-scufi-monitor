use embassy_futures::select::{Either, select};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};

use crate::{Eveniment, Notifier};

type Canal<const N: usize> = Channel<CriticalSectionRawMutex, Eveniment, N>;

static URGENTE: Canal<4> = Channel::new();
static NORMALE: Canal<8> = Channel::new();

#[derive(Clone, Copy)]
pub struct Coada;

impl Notifier for Coada {
    async fn notify(&self, eveniment: Eveniment) {
        log::info!("Eveniment in coada: {eveniment:?}");
        if eveniment.intrerupe() {
            pune(&URGENTE, eveniment);
        } else {
            pune(&NORMALE, eveniment);
        }
    }
}

// Never wait for room: a long outage must not stall the buttons, so the oldest
// event makes way.
fn pune<const N: usize>(canal: &Canal<N>, eveniment: Eveniment) {
    while canal.try_send(eveniment).is_err() {
        let _ = canal.try_receive();
    }
}

impl Coada {
    pub async fn run(self, notifier: impl Notifier) -> ! {
        loop {
            // `select` polls URGENTE first, so it wins when both have work.
            match select(URGENTE.receive(), NORMALE.receive()).await {
                Either::First(urgent) => notifier.notify(urgent).await,
                Either::Second(normal) => loop {
                    let outcome = select(URGENTE.receive(), notifier.notify(normal)).await;
                    match outcome {
                        Either::First(urgent) => notifier.notify(urgent).await,
                        Either::Second(()) => break,
                    }
                },
            }
        }
    }
}
