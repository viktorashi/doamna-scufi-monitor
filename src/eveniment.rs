use strum::IntoStaticStr;

use crate::Pozitie;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Severitate {
    Info,
    Atentie,
    Urgent,
}

#[derive(Clone, Copy, PartialEq, Debug, IntoStaticStr)]
pub enum Eveniment {
    #[strum(transparent)]
    Pozitie(Pozitie),
    #[strum(serialize = "SOS! Doamna Scufi a apasat butonul de urgenta")]
    Sos,
    #[strum(serialize = "Am primit config nou si repornesc. Acum poti schimba parola.")]
    ConfigNou,
    /// Its text is in `mesaj`: strum attributes cannot take `concat!`.
    FirmwareNou,
}

impl Eveniment {
    pub const fn intrerupe(self) -> bool {
        matches!(self, Self::Sos)
    }

    pub fn mesaj(self) -> &'static str {
        match self {
            Self::FirmwareNou => concat!(
                "Am instalat firmware v",
                env!("FIRMWARE_VERSION"),
                " si merge."
            ),
            altul => altul.into(),
        }
    }

    pub const fn severitate(self) -> Severitate {
        match self {
            Self::Pozitie(Pozitie::Liber) => Severitate::Info,
            Self::Pozitie(Pozitie::PusaPePres) | Self::ConfigNou | Self::FirmwareNou => {
                Severitate::Atentie
            }
            Self::Pozitie(Pozitie::PusaPePresMaiMult) | Self::Sos => Severitate::Urgent,
        }
    }
}
