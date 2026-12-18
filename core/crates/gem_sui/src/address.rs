use gem_hash::blake2::blake2b_256;
use primitives::Address as AddressTrait;
use primitives::hex;
use std::str::FromStr;

use crate::{
    SuiError,
    types::{Address, SignatureScheme},
};

pub struct SuiAddress(Address);

impl From<SuiAddress> for Address {
    fn from(value: SuiAddress) -> Self {
        value.0
    }
}

impl SuiAddress {
    pub fn parse(address: &str) -> Result<Self, SuiError> {
        Address::from_str(address).map(Self).map_err(|error| SuiError::invalid_input(format!("Invalid Sui address {address}: {error}")))
    }

    pub fn from_public_key(scheme: SignatureScheme, public_key: &[u8]) -> Self {
        Self(Address::new(blake2b_256(&[&[scheme.flag()], public_key].concat())))
    }
}

impl AddressTrait for SuiAddress {
    fn try_parse(address: &str) -> Option<Self> {
        Address::from_str(address).ok().map(Self)
    }

    fn as_bytes(&self) -> &[u8] {
        self.0.as_ref()
    }

    fn encode(&self) -> String {
        self.0.to_string()
    }

    fn is_valid(address: &str) -> bool {
        hex::decode(address.trim_prefix("0x")).is_ok_and(|bytes| bytes.len() == Address::LENGTH)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sui_address() {
        let address = "0xada112cfb90b44ba889cc5d39ac2bf46281e4a91f7919c693bcd9b8323e81ed2";
        let parsed = SuiAddress::try_parse(address).unwrap();

        assert_eq!(parsed.as_bytes().len(), 32);
        assert_eq!(parsed.encode(), address);
        assert_eq!(SuiAddress::parse(address).unwrap().encode(), address);
        assert!(SuiAddress::parse("invalid").is_err());
    }

    #[test]
    fn test_validate_address() {
        let address = "0xada112cfb90b44ba889cc5d39ac2bf46281e4a91f7919c693bcd9b8323e81ed2";

        assert!(SuiAddress::is_valid(address));
        assert!(SuiAddress::is_valid(&address[2..]));
        assert!(!SuiAddress::is_valid("0x5615e8ab93b9d695b6d4d6545f7792aa59e1069a"));
        assert!(!SuiAddress::is_valid(&address[..65]));
        assert!(!SuiAddress::is_valid(&address[2..65]));
        assert!(!SuiAddress::is_valid(&format!("{address}0")));
        assert!(!SuiAddress::is_valid("0x2"));
        assert!(!SuiAddress::is_valid("abc"));
        assert!(!SuiAddress::is_valid("invalid"));
    }
}
