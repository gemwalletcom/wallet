use std::str::FromStr;

use gem_hash::blake2::blake2b_256;
use serde::Deserialize;

use crate::{
    SUI_ADDRESS_ALIAS_STATE_OBJECT_ID, SuiError,
    models::ObjectId,
    types::{Address, TypeTag},
};

const DERIVED_OBJECT_ID_SCOPE: u8 = 0xf0;
const ADDRESS_ALIASES_KEY_TYPE: &str = "0x2::derived_object::DerivedObjectKey<0x2::address_alias::AliasKey>";

#[derive(Debug, Clone, Deserialize)]
pub struct AddressAliases {
    pub id: Address,
    pub aliases: Vec<Address>,
}

impl AddressAliases {
    pub fn object_id(address: &Address) -> Result<Address, SuiError> {
        let state: Address = ObjectId::from(SUI_ADDRESS_ALIAS_STATE_OBJECT_ID).into();
        let key = address.as_bytes();
        let key_type = bcs::to_bytes(&TypeTag::from_str(ADDRESS_ALIASES_KEY_TYPE)?).map_err(SuiError::from_display)?;
        let preimage = [&[DERIVED_OBJECT_ID_SCOPE], state.as_bytes(), &(key.len() as u64).to_le_bytes(), key, &key_type].concat();
        Ok(Address::new(blake2b_256(&preimage)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_address_aliases_object_id() {
        for (address, object_id) in [
            ("0xf4249184879f728bbef51b9830e98994097fc3fbfbe371e043d22a2de80bdac9", "0xa4eb36c4e9ae74508a0f3909d804d4424dce2c4d31b5cf4a404577e752f79b31"),
            ("0x93f65b8c16c263343bbf66cf9f8eef69cb1dbc92d13f0c331b0dcaeb76b4aab6", "0x328be140c555dbabba8f24b7b0b8a3b859e78f05570898b89fc2a1592db3df50"),
        ] {
            assert_eq!(AddressAliases::object_id(&Address::from_str(address).unwrap()).unwrap().to_string(), object_id);
        }
    }
}
