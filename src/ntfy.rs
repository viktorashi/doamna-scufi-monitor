//! Queue notifications without making the pressure-plate task wait for Wi-Fi.

use embassy_executor::Spawner;
use embassy_net::Stack;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};

use crate::{DebugNotifier, MESAJ_IN_PAT, MESAJ_IN_PICIOARE, Notifier, http};

static NOTIFICATIONS: Channel<CriticalSectionRawMutex, Notification, 8> = Channel::new();

struct Notification {
    message: &'static str,
    priority: &'static str,
}

pub struct NtfyNotifier;

impl NtfyNotifier {
    pub fn start(stack: Stack<'static>, spawner: Spawner) -> Self {
        // A topic URL needs plain HTTP, a host, and a non-empty path. The HTTP
        // client still validates the full URL when it sends a notification.
        const fn has_topic_url(url: &str) -> bool {
            let bytes = url.as_bytes();
            let scheme = b"http://";
            if bytes.len() <= scheme.len() {
                return false;
            }
            let mut i = 0;
            while i < scheme.len() {
                if bytes[i] != scheme[i] {
                    return false;
                }
                i += 1;
            }
            while i < bytes.len() && bytes[i] != b'/' {
                if bytes[i] <= b' ' || bytes[i] >= 0x7f || bytes[i] == b'?' || bytes[i] == b'#' {
                    return false;
                }
                i += 1;
            }
            if i == scheme.len() || i + 1 >= bytes.len() {
                return false;
            }
            i += 1;
            if bytes[i] == b'?' || bytes[i] == b'#' || bytes[i] == b'/' {
                return false;
            }
            while i < bytes.len() {
                if bytes[i] <= b' ' || bytes[i] >= 0x7f {
                    return false;
                }
                i += 1;
            }
            true
        }
        const URL: &str = env!(
            "NTFY_TOPIC_URL",
            "NTFY_TOPIC_URL is required with the ntfy feature"
        );
        const _: () = assert!(
            has_topic_url(URL),
            "NTFY_TOPIC_URL must be an http:// URL with a host and topic"
        );
        spawner.spawn(send_notifications(stack, URL).expect("ntfy task already running"));
        Self
    }

    fn enqueue(&self, message: &'static str, priority: &'static str) {
        if NOTIFICATIONS
            .try_send(Notification { message, priority })
            .is_err()
        {
            panic!("ntfy queue full: cannot send notification");
        }
    }
}

impl Notifier for NtfyNotifier {
    fn in_pat(&mut self) {
        DebugNotifier.in_pat();
        self.enqueue(MESAJ_IN_PAT, "1");
    }

    fn in_picioare(&mut self) {
        DebugNotifier.in_picioare();
        self.enqueue(MESAJ_IN_PICIOARE, "5");
    }
}

#[embassy_executor::task]
async fn send_notifications(stack: Stack<'static>, topic_url: &'static str) -> ! {
    let client = http::Client::new(stack);
    loop {
        let notification = NOTIFICATIONS.receive().await;
        assert!(
            stack.is_config_up(),
            "ntfy unavailable: no IP configuration"
        );
        let result = client
            .post(
                topic_url,
                notification.message.as_bytes(),
                &[("Priority", notification.priority)],
            )
            .await;
        match result {
            Ok(()) => {}
            Err(http::Error::Timeout) => panic!("ntfy notification timed out"),
            Err(http::Error::Request(error)) => panic!("ntfy request failed: {:?}", error),
            Err(http::Error::Status(status)) => {
                panic!("ntfy rejected notification: HTTP {}", status)
            }
        }
        log::info!("ntfy notification accepted");
    }
}
