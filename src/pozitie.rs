//! Pressure plate states and their stored form.

use sequential_storage::map::{SerializationError, Value};

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Pozitie {
    #[default]
    Liber,
    PusaPePres,
    PusaPePresMaiMult,
}

impl<'a> Value<'a> for Pozitie {
    fn serialize_into(&self, buffer: &mut [u8]) -> Result<usize, SerializationError> {
        <u8 as Value>::serialize_into(&self.to_stored(), buffer)
    }

    fn deserialize_from(buffer: &'a [u8]) -> Result<(Self, usize), SerializationError> {
        let (value, size) = <u8 as Value>::deserialize_from(buffer)?;
        let pozitie = Self::from_stored(value).ok_or(SerializationError::InvalidFormat)?;
        Ok((pozitie, size))
    }
}

impl Pozitie {
    pub const fn to_stored(self) -> u8 {
        match self {
            Self::Liber => 0,
            Self::PusaPePres => 1,
            Self::PusaPePresMaiMult => 2,
        }
    }

    pub const fn from_stored(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Liber),
            1 => Some(Self::PusaPePres),
            2 => Some(Self::PusaPePresMaiMult),
            _ => None,
        }
    }
}
