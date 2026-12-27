//! Queue notifications without making the pressure-plate task wait for Wi-Fi.

use embassy_executor::Spawner;
use embassy_net::Stack;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use esp_hal::peripherals::WIFI;
use static_cell::StaticCell;

use crate::{DebugNotifier, MESAJ_IN_PAT, MESAJ_IN_PICIOARE, Notifier, http, network};

static NOTIFICATIONS: Channel<CriticalSectionRawMutex, Notification, 8> = Channel::new();
static WIFI_HEAP_INITIALIZED: StaticCell<()> = StaticCell::new();

struct Notification {
    message: &'static str,
    priority: &'static str,
}

/// Compile-time configuration supplied by `ntfy_config!()`.
pub struct NtfyConfig {
    ssid: &'static str,
    password: &'static str,
    topic_url: &'static str,
}

impl NtfyConfig {
    pub const fn new(ssid: &'static str, password: &'static str, topic_url: &'static str) -> Self {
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
        assert!(
            has_topic_url(topic_url),
            "NTFY_TOPIC_URL must be an http:// URL with a host and topic"
        );
        Self {
            ssid,
            password,
            topic_url,
        }
    }
}

pub struct NtfyNotifier {
    _private: (),
}

impl NtfyNotifier {
    /// Starts Wi-Fi and the sender after the application has started the RTOS.
    pub async fn start(wifi: WIFI<'static>, spawner: Spawner, config: NtfyConfig) -> Self {
        WIFI_HEAP_INITIALIZED.init(());
        // The radio needs additional heap; register this region only once.
        esp_alloc::heap_allocator!(size: 36 * 1024);
        let stack = network::start(wifi, spawner, config.ssid, config.password).await;
        spawner
            .spawn(send_notifications(stack, config.topic_url).expect("ntfy task already running"));
        Self { _private: () }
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
