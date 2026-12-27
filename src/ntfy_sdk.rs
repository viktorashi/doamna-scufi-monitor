//! Small, allocation-free types for the ntfy HTTP API.

/// ntfy priorities, from silent/minimum to urgent/maximum.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Priority {
    Min = 1,
    Low,
    #[default]
    Default,
    High,
    Max,
}

impl Priority {
    /// Numeric value expected by ntfy's `Priority` HTTP header.
    pub const fn as_header_value(self) -> &'static str {
        // Priorities are contiguous from 1 to 5; these are their text forms.
        const VALUES: [&str; 5] = ["1", "2", "3", "4", "5"];
        VALUES[self as usize - 1]
    }
}

/// A text notification with a valid ntfy priority.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Notification<'a> {
    message: &'a str,
    priority: Priority,
}

impl<'a> Notification<'a> {
    pub const fn new(message: &'a str, priority: Priority) -> Self {
        Self { message, priority }
    }

    pub const fn message(self) -> &'a str {
        self.message
    }

    pub const fn priority(self) -> Priority {
        self.priority
    }

    /// The HTTP header for this notification's priority.
    pub const fn priority_header(self) -> (&'static str, &'static str) {
        ("Priority", self.priority.as_header_value())
    }
}

pub(crate) const AUTH_PATH: &str = "/auth";
pub(crate) const AUTH_URL_CAPACITY: usize = 256;
pub(crate) const MAX_TOPIC_URL_LEN: usize = AUTH_URL_CAPACITY - AUTH_PATH.len();
pub(crate) const MAX_TOPIC_LEN: usize = 64;
