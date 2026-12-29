use embassy_time::{Duration, Timer};
use esp_hal::gpio::Input;

use crate::{Eveniment, Notifier};

pub struct ButonSOS<'d, N: Notifier> {
    input: Input<'d>,
    notifier: N,
    debounce_holup_ms: Duration,
}

impl<'d, N: Notifier> ButonSOS<'d, N> {
    pub fn new(input: Input<'d>, notifier: N) -> Self {
        Self {
            input,
            notifier,
            debounce_holup_ms: Duration::from_millis(10),
        }
    }
    pub async fn run(&mut self) -> ! {
        loop {
            self.wait_pressed().await;
            self.notifier.notify(Eveniment::Sos).await;
        }
    }

    pub async fn wait_pressed(&mut self) {
        loop {
            self.input.wait_for_falling_edge().await;
            Timer::after(self.debounce_holup_ms).await;
            if self.input.is_low() {
                return;
            }
        }
    }
}
