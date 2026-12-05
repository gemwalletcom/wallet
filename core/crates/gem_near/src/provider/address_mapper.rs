use primitives::AddressStatus;

use crate::{constants::ML_DSA_65_KEY_HASH_PREFIX, models::AccountAccessKeyList};

pub(super) fn map_address_status(public_key: &str, access_keys: &AccountAccessKeyList, account_exists: bool) -> Vec<AddressStatus> {
    let has_full_access = access_keys
        .keys
        .iter()
        .any(|entry| (entry.public_key == public_key || entry.public_key.starts_with(ML_DSA_65_KEY_HASH_PREFIX)) && entry.access_key.permission.is_full_access());
    match !account_exists || has_full_access {
        true => vec![],
        false => vec![AddressStatus::ExternallyControlled],
    }
}
