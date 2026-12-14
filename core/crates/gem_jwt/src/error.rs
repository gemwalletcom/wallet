use std::error::Error;

use strum::Display;

#[derive(Debug, Clone, PartialEq, Eq, Display)]
pub enum JwtError {
    #[strum(to_string = "invalid JWT key")]
    InvalidKey,
    #[strum(to_string = "invalid JWT")]
    InvalidToken,
    #[strum(to_string = "invalid JWT signature")]
    InvalidSignature,
    #[strum(to_string = "invalid JWT claims")]
    InvalidClaims,
}

impl Error for JwtError {}
