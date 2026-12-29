use crate::{Eveniment, Severitate};

pub trait Notifier {
    /// Must be safe to cancel: an urgent event drops the future midway and it
    /// gets called again later.
    fn notify(&self, eveniment: Eveniment) -> impl core::future::Future<Output = ()>;
}

/// Without a configured notifier events still reach the serial log.
impl<N: Notifier> Notifier for Option<N> {
    async fn notify(&self, eveniment: Eveniment) {
        match self {
            Some(notifier) => notifier.notify(eveniment).await,
            None => DebugNotifier.notify(eveniment).await,
        }
    }
}

#[derive(Clone, Copy)]
pub struct DebugNotifier;

impl Notifier for DebugNotifier {
    async fn notify(&self, eveniment: Eveniment) {
        match eveniment.severitate() {
            Severitate::Info => log::debug!("{}", eveniment.mesaj()),
            Severitate::Atentie => log::warn!("{}", eveniment.mesaj()),
            Severitate::Urgent => log::error!("{}", eveniment.mesaj()),
        }
    }
}
