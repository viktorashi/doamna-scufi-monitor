#[cfg(test)]
#[path = "../../../src/ntfy_probe.rs"]
mod ntfy_probe;
#[cfg(test)]
#[path = "../../../src/ntfy_sdk.rs"]
mod ntfy_sdk;
#[cfg(test)]
#[path = "../../../src/outbox.rs"]
mod outbox;
#[cfg(test)]
#[path = "../../../src/retry_after.rs"]
mod retry_after;

#[cfg(test)]
mod tests {
    use super::{
        ntfy_probe,
        ntfy_sdk::{self, Notification, Priority},
        outbox::Outbox,
        retry_after,
    };
    use core::{
        future::Future,
        pin::Pin,
        task::{Context, Poll},
    };
    use futures::{executor::block_on, task::noop_waker_ref};

    fn poll<F: Future>(future: Pin<&mut F>) -> Poll<F::Output> {
        future.poll(&mut Context::from_waker(noop_waker_ref()))
    }

    #[test]
    fn ntfy_priorities_use_the_official_numeric_wire_values() {
        for (priority, value, header) in [
            (Priority::Min, 1, "1"),
            (Priority::Low, 2, "2"),
            (Priority::Default, 3, "3"),
            (Priority::High, 4, "4"),
            (Priority::Max, 5, "5"),
        ] {
            assert_eq!(priority as u8, value);
            assert_eq!(priority.as_header_value(), header);
            let notification = Notification::new("test", priority);
            assert_eq!(notification.message(), "test");
            assert_eq!(notification.priority(), priority);
            assert_eq!(notification.priority_header(), ("Priority", header));
        }
        assert_eq!(Priority::default(), Priority::Default);
        assert_eq!(ntfy_sdk::AUTH_PATH, "/auth");
        assert_eq!(
            ntfy_sdk::MAX_TOPIC_URL_LEN + ntfy_sdk::AUTH_PATH.len(),
            ntfy_sdk::AUTH_URL_CAPACITY
        );
        assert_eq!(ntfy_sdk::MAX_TOPIC_LEN, 64);
    }

    #[test]
    fn topic_probe_accepts_only_valid_success_response() {
        assert!(ntfy_probe::has_read_access(b"{\"success\":true}\n"));
        assert!(!ntfy_probe::has_read_access(b"{\"success\":false}"));
        assert!(!ntfy_probe::has_read_access(
            b"<html>not an ntfy response</html>"
        ));
        assert!(!ntfy_probe::has_read_access(b"{\"success\":true}garbage"));
        assert!(!ntfy_probe::has_read_access(b"{}"));
    }

    #[test]
    fn numeric_retry_after_is_bounded_and_invalid_values_are_ignored() {
        assert_eq!(retry_after::parse(b" 120 "), Some(120));
        assert_eq!(retry_after::parse(b"0"), Some(1));
        assert_eq!(retry_after::parse(b"99999999"), Some(30 * 24 * 60 * 60));
        assert_eq!(retry_after::parse(b"tomorrow"), None);
        assert_eq!(retry_after::parse(&[0xff]), None);
    }

    #[test]
    fn full_queue_flushes_in_flight_and_queued_items_before_new_item() {
        let queue = Outbox::<u8, 2>::new();
        let mut sequence = 0;
        block_on(queue.push(1, &mut sequence));
        block_on(queue.push(2, &mut sequence));
        let mut push = Box::pin(queue.push(3, &mut sequence));
        assert!(poll(push.as_mut()).is_pending());

        assert_eq!(block_on(queue.next()), 1);
        assert!(poll(push.as_mut()).is_pending()); // flush marker enqueued
        assert_eq!(block_on(queue.next()), 2);
        assert!(poll(push.as_mut()).is_pending()); // item 2 still in flight

        let mut next = Box::pin(queue.next()); // marks item 2 complete, hits barrier
        assert!(poll(next.as_mut()).is_pending());
        assert!(poll(push.as_mut()).is_ready());
        assert_eq!(poll(next.as_mut()), Poll::Ready(3));
    }

    #[test]
    fn stale_flush_ack_after_cancellation_cannot_release_new_flush() {
        let queue = Outbox::<u8, 1>::new();
        let mut sequence = 0;
        block_on(queue.push(1, &mut sequence));
        let mut first = Box::pin(queue.push(2, &mut sequence));
        assert!(poll(first.as_mut()).is_pending());
        assert_eq!(block_on(queue.next()), 1);
        assert!(poll(first.as_mut()).is_pending()); // flush marker enqueued
        drop(first);

        let mut worker = Box::pin(queue.next());
        assert!(poll(worker.as_mut()).is_pending()); // stale ack from first flush
        block_on(queue.push(3, &mut sequence));
        assert_eq!(poll(worker.as_mut()), Poll::Ready(3));
        drop(worker);

        block_on(queue.push(4, &mut sequence));
        let mut second = Box::pin(queue.push(5, &mut sequence));
        assert!(poll(second.as_mut()).is_pending());
        assert_eq!(block_on(queue.next()), 4);
        assert!(poll(second.as_mut()).is_pending()); // stale ack must not complete it
        let mut worker = Box::pin(queue.next());
        assert!(poll(worker.as_mut()).is_pending());
        assert!(poll(second.as_mut()).is_ready());
        assert_eq!(poll(worker.as_mut()), Poll::Ready(5));
    }
}
