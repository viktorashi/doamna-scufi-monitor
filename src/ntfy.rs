use embassy_net::Stack;
use embassy_time::{Duration, Timer};

use crate::{
    Eveniment, Notifier, Severitate, http,
    ntfy_sdk_core::{Notification, Priority},
};

const INITIAL_RETRY_SECONDS: u64 = 5;
const MAX_RETRY_SECONDS: u64 = 60;

pub struct NtfyNotifier {
    stack: Stack<'static>,
    client: http::Client<'static>,
    topic_url: &'static str,
}

impl NtfyNotifier {
    pub fn new(stack: Stack<'static>, topic_url: &'static str) -> Self {
        Self {
            stack,
            client: http::Client::new(stack),
            topic_url,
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
                    // Sending is the deepest stack path.
                    crate::raporteaza_memoria();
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
