/// Writes each number once: the header text is made from the discriminant.
macro_rules! priority {
    ($($(#[$atribut:meta])* $nume:ident = $valoare:literal,)+) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        #[repr(u8)]
        pub enum Priority {
            $($(#[$atribut])* $nume = $valoare,)+
        }

        impl Priority {
            pub const fn as_header_value(self) -> &'static str {
                match self {
                    $(Self::$nume => stringify!($valoare),)+
                }
            }
        }
    };
}

priority! {
    Min = 1,
    Low = 2,
    #[default]
    Default = 3,
    High = 4,
    Max = 5,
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
        ("Priority", self.priority.as_header_value())
    }
}
