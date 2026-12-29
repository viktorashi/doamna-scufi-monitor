use embassy_executor::Spawner;
use embassy_net::Stack;
use embassy_time::{Duration, Timer};
use esp_hal::peripherals::WIFI;
use static_cell::StaticCell;

use crate::{
    Eveniment, Notifier, Severitate, http, network,
    ntfy_sdk_core::{Notification, Priority},
    setari::Retele,
};

const WIFI_HEAP_SIZE: usize = 36 * 1024;
const INITIAL_RETRY_SECONDS: u64 = 5;
const MAX_RETRY_SECONDS: u64 = 60;

static WIFI_HEAP_INITIALIZED: StaticCell<()> = StaticCell::new();

pub struct NtfyNotifier {
    stack: Stack<'static>,
    client: http::Client<'static>,
    topic_url: &'static str,
}

impl NtfyNotifier {
    /// Starts Wi-Fi after the application has started the RTOS.
    /// `None` if there is no network to connect to.
    pub fn start(wifi: WIFI<'static>, spawner: Spawner, retele: &'static Retele) -> Option<Self> {
        let topic_url = &retele.first()?.ntfy;
        WIFI_HEAP_INITIALIZED.init(());
        // The radio needs additional heap; register this region only once.
        esp_alloc::heap_allocator!(size: WIFI_HEAP_SIZE);
        let stack = network::start(wifi, spawner, retele);
        Some(Self {
            stack,
            client: http::Client::new(stack),
            topic_url,
        })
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
