use std::error::Error;

use primitives::{AddressStatus, decode_hex};

const EIP7702_DELEGATION_PREFIX: [u8; 3] = [0xef, 0x01, 0x00];

pub fn is_delegated_account(code: &[u8]) -> bool {
    code.starts_with(&EIP7702_DELEGATION_PREFIX)
}

pub fn map_address_status(code: &str) -> Result<Vec<AddressStatus>, Box<dyn Error + Send + Sync>> {
    Ok(match is_delegated_account(&decode_hex(code)?) {
        true => vec![AddressStatus::SmartAccount7702],
        false => vec![],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_address_status() {
        assert_eq!(map_address_status("0xef010063c0c19a282a1b52b07dd5a65b58948a07dae32b").unwrap(), vec![AddressStatus::SmartAccount7702]);
        assert_eq!(map_address_status("0x").unwrap(), vec![]);
        assert_eq!(map_address_status("0x6080").unwrap(), vec![]);
        assert!(map_address_status("0xzz").is_err());
    }
}
