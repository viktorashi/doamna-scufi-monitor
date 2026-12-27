//! Queue notifications without making the pressure-plate task wait for Wi-Fi.

use embassy_executor::Spawner;
use embassy_net::Stack;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use embassy_time::{Duration, Timer};

use crate::{DebugNotifier, MESAJ_IN_PAT, MESAJ_IN_PICIOARE, Notifier, http};

static NOTIFICATIONS: Channel<CriticalSectionRawMutex, Notification, 8> = Channel::new();

struct Notification {
    message: &'static str,
    priority: &'static str,
}

pub struct NtfyNotifier {
    available: bool,
}

impl NtfyNotifier {
    pub fn start(stack: Option<Stack<'static>>, spawner: Spawner) -> Self {
        if let Some(stack) = stack {
            spawner.spawn(send_notifications(stack).expect("ntfy task already running"));
        }
        Self {
            available: stack.is_some(),
        }
    }

    fn enqueue(&self, message: &'static str, priority: &'static str) {
        if !self.available {
            log::error!("ntfy unavailable: notification lost");
            return;
        }
        if NOTIFICATIONS
            .try_send(Notification { message, priority })
            .is_err()
        {
            log::error!("ntfy queue full: notification lost");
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
async fn send_notifications(stack: Stack<'static>) -> ! {
    let client = http::Client::new(stack);
    loop {
        let notification = NOTIFICATIONS.receive().await;
        loop {
            stack.wait_config_up().await;
            match client
                .post(
                    URL,
                    notification.message.as_bytes(),
                    &[("Priority", notification.priority)],
                )
                .await
            {
                Ok(()) => {
                    log::info!("ntfy notification accepted");
                    break;
                }
                // Redirects require TLS or another URL; most 4xx responses won't
                // be fixed by retrying. Timeouts and rate limits can be transient.
                Err(http::Error::Status(status))
                    if (300..400).contains(&status)
                        || ((400..500).contains(&status) && status != 408 && status != 429) =>
                {
                    log::error!("ntfy rejected notification: HTTP {}", status);
                    break;
                }
                Err(http::Error::Request(error)) => {
                    log::error!("ntfy request failed, retrying: {:?}", error);
                }
                Err(error) => log::error!("ntfy send failed, retrying: {:?}", error),
            }
            Timer::after(Duration::from_secs(10)).await;
        }
    }
}
