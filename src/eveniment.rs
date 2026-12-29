use crate::Pozitie;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Severitate {
    Info,
    Atentie,
    Urgent,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Eveniment {
    Pozitie(Pozitie),
    Sos,
    ConfigNou,
    FirmwareNou,
}

impl Eveniment {
    pub const fn intrerupe(self) -> bool {
        matches!(self, Self::Sos)
    }

    pub const fn mesaj(self) -> &'static str {
        match self {
            Self::Pozitie(Pozitie::Liber) => "Presul e liber",
            Self::Pozitie(Pozitie::PusaPePres) => "Doamna Scufi a pus picioarele pe preș",
            Self::Pozitie(Pozitie::PusaPePresMaiMult) => {
                "BĂĂ VEZI stă Doamna Scufi pe preș de ceva timpp"
            }
            Self::Sos => "SOS! Doamna Scufi a apasat butonul de urgenta",
            Self::ConfigNou => "Am primit config nou si repornesc. Acum poti schimba parola.",
            Self::FirmwareNou => {
                concat!(
                    "Am instalat firmware v",
                    env!("FIRMWARE_VERSION"),
                    " si merge."
                )
            }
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
