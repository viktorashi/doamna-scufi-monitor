use core::sync::atomic::{AtomicBool, Ordering};

use embassy_futures::select::{Either, select};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};

use crate::{Eveniment, Notifier};

type Canal<const N: usize> = Channel<CriticalSectionRawMutex, Eveniment, N>;

static URGENTE: Canal<4> = Channel::new();
static NORMALE: Canal<8> = Channel::new();
static IN_TRIMITERE: AtomicBool = AtomicBool::new(false);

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
    /// Nothing waiting and nothing being sent.
    pub fn goala() -> bool {
        URGENTE.is_empty() && NORMALE.is_empty() && !IN_TRIMITERE.load(Ordering::Relaxed)
    }

    pub async fn run(self, notifier: impl Notifier) -> ! {
        loop {
            // `select` polls URGENTE first, so it wins when both have work.
            IN_TRIMITERE.store(false, Ordering::Relaxed);
            let eveniment = select(URGENTE.receive(), NORMALE.receive()).await;
            IN_TRIMITERE.store(true, Ordering::Relaxed);
            match eveniment {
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
