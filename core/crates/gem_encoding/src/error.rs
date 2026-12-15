use std::fmt;

use strum::Display;

#[derive(Debug)]
pub enum EncodingError {
    Invalid(EncodingType, String),
}

#[derive(Debug, Clone, Copy, Display)]
#[strum(serialize_all = "lowercase")]
pub enum EncodingType {
    Base32,
    Base58,
    Base64,
    Hex,
}

impl fmt::Display for EncodingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(encoding, msg) => write!(f, "invalid {encoding}: {msg}"),
        }
    }
}

impl std::error::Error for EncodingError {}

impl From<EncodingError> for String {
    fn from(err: EncodingError) -> Self {
        err.to_string()
    }
}
