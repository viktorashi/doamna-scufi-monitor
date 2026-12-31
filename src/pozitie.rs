use sequential_storage::map::{SerializationError, Value};
use strum::{FromRepr, IntoStaticStr};

/// The numbers are what is saved in flash, the strings what gets sent.
#[derive(Clone, Copy, PartialEq, Debug, Default, FromRepr, IntoStaticStr)]
#[repr(u8)]
pub enum Pozitie {
    #[default]
    #[strum(serialize = "Presul e liber")]
    Liber = 0,
    #[strum(serialize = "Doamna Scufi a pus picioarele pe preș")]
    PusaPePres = 1,
    #[strum(serialize = "BĂĂ VEZI stă Doamna Scufi pe preș de ceva timpp")]
    PusaPePresMaiMult = 2,
}

impl<'a> Value<'a> for Pozitie {
    fn serialize_into(&self, buffer: &mut [u8]) -> Result<usize, SerializationError> {
        <u8 as Value>::serialize_into(&(*self as u8), buffer)
    }

    fn deserialize_from(buffer: &'a [u8]) -> Result<(Self, usize), SerializationError> {
        let (value, size) = <u8 as Value>::deserialize_from(buffer)?;
        let pozitie = Self::from_repr(value).ok_or(SerializationError::InvalidFormat)?;
        Ok((pozitie, size))
    }
}
