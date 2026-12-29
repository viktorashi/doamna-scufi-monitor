use embassy_time::{Duration, Timer};
use esp_hal::gpio::Input;

/// A pressure plate wired between an input with pull-up and ground.
/// Closed (pressed) is low; open (released) is high.
pub struct Pres<'d> {
    input: Input<'d>,
    debounce_holup_ms: Duration,
    trebuie_eliberat: bool,
}

impl<'d> Pres<'d> {
    pub fn new(input: Input<'d>) -> Self {
        Self {
            input,
            debounce_holup_ms: Duration::from_millis(30),
            // Ignore a plate that is already pressed on startup.
            trebuie_eliberat: true,
        }
    }

    /// Wait for a new, debounced press. Rearm after the previous release first.
    pub async fn wait_closed(&mut self) {
        if self.trebuie_eliberat {
            self.wait_open().await;
        }

        loop {
            self.input.wait_for_falling_edge().await;
            Timer::after(self.debounce_holup_ms).await;
            if self.input.is_low() {
                self.trebuie_eliberat = true;
                return;
            }
        }
    }

    /// Wait until the plate is released and still reads high after the delay.
    pub async fn wait_open(&mut self) {
        loop {
            self.input.wait_for_high().await;
            Timer::after(self.debounce_holup_ms).await;
            if self.input.is_high() {
                self.trebuie_eliberat = false;
                return;
            }
        }
    }
}
