use gem_encoding::{EncodingError, decode_base58};
use primitives::Chain;

#[derive(Debug, Clone, PartialEq)]
pub enum SignDigestType {
    Eip191,
    Eip712,
    Base58,
    SuiPersonal,
    Siwe,
    TonPersonal,
    TronPersonal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignMessage {
    pub chain: Chain,
    pub sign_type: SignDigestType,
    pub data: Vec<u8>,
}

impl SignMessage {
    pub fn content(&self) -> Result<Vec<u8>, EncodingError> {
        match self.sign_type {
            SignDigestType::Base58 => decode_base58(&self.data),
            SignDigestType::Eip191 | SignDigestType::Eip712 | SignDigestType::SuiPersonal | SignDigestType::Siwe | SignDigestType::TonPersonal | SignDigestType::TronPersonal => Ok(self.data.clone()),
        }
    }
}
