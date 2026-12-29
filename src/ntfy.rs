use embassy_executor::Spawner;
use embassy_net::Stack;
use embassy_time::{Duration, Timer};
use esp_hal::peripherals::WIFI;
use heapless::String;
use static_cell::StaticCell;

use crate::{
    Eveniment, Notifier, Severitate, http, network, ntfy_probe,
    ntfy_sdk_core::{self, Notification, Priority},
};

const WIFI_HEAP_SIZE: usize = 36 * 1024;
const INITIAL_RETRY_SECONDS: u64 = 5;
const MAX_RETRY_SECONDS: u64 = 60;
const PROBE_ATTEMPTS: u8 = 3;
const PROBE_RETRY_INTERVAL: Duration = Duration::from_secs(3);

static WIFI_HEAP_INITIALIZED: StaticCell<()> = StaticCell::new();

#[macro_export]
macro_rules! ntfy_config {
    () => {{
        const CONFIG: $crate::NtfyConfig = $crate::NtfyConfig::new(
            env!("SSID", "SSID is required for NtfyNotifier"),
            env!("PASSWORD", "PASSWORD is required for NtfyNotifier"),
            env!(
                "NTFY_TOPIC_URL",
                "NTFY_TOPIC_URL is required for NtfyNotifier"
            ),
        );
        CONFIG
    }};
}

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
            if i == scheme.len()
                || i + 1 >= bytes.len()
                || bytes.len() > ntfy_sdk_core::MAX_TOPIC_URL_LEN
            {
                return false;
            }
            i += 1;
            if bytes.len() - i > ntfy_sdk_core::MAX_TOPIC_LEN {
                return false;
            }
            while i < bytes.len() {
                let c = bytes[i];
                if !(c >= b'a' && c <= b'z'
                    || c >= b'A' && c <= b'Z'
                    || c >= b'0' && c <= b'9'
                    || c == b'_'
                    || c == b'-')
                {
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
    stack: Stack<'static>,
    client: http::Client<'static>,
    topic_url: &'static str,
}

impl NtfyNotifier {
    /// Starts Wi-Fi after the application has started the RTOS.
    pub fn start(wifi: WIFI<'static>, spawner: Spawner, config: NtfyConfig) -> Self {
        WIFI_HEAP_INITIALIZED.init(());
        // The radio needs additional heap; register this region only once.
        esp_alloc::heap_allocator!(size: WIFI_HEAP_SIZE);
        let stack = network::start(wifi, spawner, config.ssid, config.password);
        spawner.spawn(probe_topic(stack, config.topic_url).expect("probe task already running"));
        Self {
            stack,
            client: http::Client::new(stack),
            topic_url: config.topic_url,
        }
    }
}

impl Notifier for NtfyNotifier {
    async fn notify(&self, eveniment: Eveniment) {
        let priority = match eveniment.severitate() {
            Severitate::Info => Priority::Min,
            Severitate::Atentie => Priority::High,
            Severitate::Urgent => Priority::Max,
        };
        let notification = Notification::new(eveniment.mesaj(), priority);
        let mut retry_seconds = INITIAL_RETRY_SECONDS;
        loop {
            self.stack.wait_config_up().await;
            match self
                .client
                .post(
                    self.topic_url,
                    notification.message().as_bytes(),
                    &[notification.priority_header()],
                )
                .await
            {
                Ok(()) => {
                    log::info!("ntfy notification accepted");
                    return;
                }
                Err(error) => {
                    let delay = match error {
                        http::Error::Status {
                            retry_after_seconds: Some(seconds),
                            ..
                        } => retry_seconds.max(seconds),
                        _ => retry_seconds,
                    };
                    log::error!("ntfy send failed ({error}); retry in {delay}s");
                    Timer::after(Duration::from_secs(delay)).await;
                    retry_seconds = (retry_seconds * 2).min(MAX_RETRY_SECONDS);
                }
            }
        }
    }
}

/// `/auth` checks read access without publishing. It cannot prove write access
/// or that a subscriber exists; ntfy creates topics on first use.
#[embassy_executor::task]
async fn probe_topic(stack: Stack<'static>, topic_url: &'static str) {
    stack.wait_config_up().await;
    let mut url = String::<{ ntfy_sdk_core::AUTH_URL_CAPACITY }>::new();
    // NtfyConfig validates the length, so appending /auth always fits.
    url.push_str(topic_url).expect("validated topic URL");
    url.push_str(ntfy_sdk_core::AUTH_PATH)
        .expect("validated topic URL");
    let client = http::Client::new(stack);
    for attempt in 1..=PROBE_ATTEMPTS {
        let mut buffer = [0; 1024];
        let valid = match client.get(&url, &mut buffer).await {
            Ok(body) => ntfy_probe::has_read_access(body),
            Err(error) => {
                log::error!("ntfy topic probe failed: {error}");
                false
            }
        };
        if valid {
            log::info!("ntfy topic read-access probe succeeded");
            return;
        }
        if attempt < PROBE_ATTEMPTS {
            Timer::after(PROBE_RETRY_INTERVAL).await;
        }
    }
    log::error!("ntfy topic access probe failed after {PROBE_ATTEMPTS} attempts");
}
