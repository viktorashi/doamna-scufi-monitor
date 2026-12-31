use strum::IntoStaticStr;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, IntoStaticStr)]
#[strum(const_into_str)]
#[repr(u8)]
pub enum Priority {
    #[strum(serialize = "1")]
    Min,
    #[strum(serialize = "2")]
    Low,
    #[default]
    #[strum(serialize = "3")]
    Default,
    #[strum(serialize = "4")]
    High,
    #[strum(serialize = "5")]
    Max,
}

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

    pub const fn priority_header(self) -> (&'static str, &'static str) {
        ("Priority", self.priority.into_str())
    }
}
