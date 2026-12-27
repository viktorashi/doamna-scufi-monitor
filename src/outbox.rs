//! Bounded FIFO with an explicit flush barrier when the queue is full.

use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    channel::{Channel, TrySendError},
    signal::Signal,
};

enum Work<T> {
    Item(T),
    Flush(u64),
}

/// One producer and one worker. The worker must complete an item before
/// calling `next` again; a flush waits for all earlier items to complete.
pub(crate) struct Outbox<T, const N: usize> {
    queue: Channel<CriticalSectionRawMutex, Work<T>, N>,
    flushed: Signal<CriticalSectionRawMutex, u64>,
}

impl<T, const N: usize> Outbox<T, N> {
    pub const fn new() -> Self {
        Self {
            queue: Channel::new(),
            flushed: Signal::new(),
        }
    }

    /// Full means flush pending work before enqueuing this item, not discard it.
    pub async fn push(&self, item: T, flush_id: &mut u64) {
        if let Err(TrySendError::Full(item)) = self.queue.try_send(Work::Item(item)) {
            *flush_id = flush_id.wrapping_add(1);
            let id = *flush_id;
            log::error!("ntfy queue full; waiting for flush");
            self.queue.send(Work::Flush(id)).await;
            // An earlier cancelled flush may still signal; ignore its ID.
            while self.flushed.wait().await != id {}
            self.queue.send(item).await;
        }
    }

    pub async fn next(&self) -> T {
        loop {
            match self.queue.receive().await {
                Work::Item(item) => return item,
                Work::Flush(id) => self.flushed.signal(id),
            }
        }
    }
}
