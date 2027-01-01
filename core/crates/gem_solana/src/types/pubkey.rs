use gem_encoding::{
    borsh::{BorshDeserialize, DecodeError, Reader},
    decode_base58, encode_base58,
};
use std::{cmp::Ordering, fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error as DeserializeError};

use crate::{Result as SolanaResult, SolanaError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pubkey([u8; 32]);

impl BorshDeserialize for Pubkey {
    #[inline]
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        reader.bytes().map(Self)
    }
}

impl FromStr for Pubkey {
    type Err = SolanaError;

    fn from_str(s: &str) -> SolanaResult<Self> {
        Self::from_base58(s)
    }
}

impl Ord for Pubkey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

impl PartialOrd for Pubkey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Serialize for Pubkey {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_base58())
    }
}

impl<'de> Deserialize<'de> for Pubkey {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let s = <String as Deserialize>::deserialize(deserializer)?;
        Self::from_base58(&s).map_err(DeserializeError::custom)
    }
}

impl fmt::Display for Pubkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_base58())
    }
}

impl Pubkey {
    const MAX_ENCODED_LENGTH: usize = 44;

    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub fn from_base58(s: &str) -> SolanaResult<Self> {
        if s.len() > Self::MAX_ENCODED_LENGTH {
            return Err(SolanaError::invalid_input("Solana public key is too long"));
        }
        let bytes = decode_base58(s).map_err(|_| SolanaError::invalid_input(format!("Invalid public key: failed to decode base58: {s}")))?;

        if bytes.len() != 32 {
            return Err(SolanaError::invalid_input(format!("Invalid public key length: {}, expected: 32", bytes.len())));
        }

        let bytes = bytes.try_into().map_err(|bytes: Vec<u8>| SolanaError::invalid_input(format!("Invalid public key length: {}, expected: 32", bytes.len())))?;
        Ok(Self(bytes))
    }

    pub fn to_base58(&self) -> String {
        encode_base58(self.0)
    }

    pub fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}
