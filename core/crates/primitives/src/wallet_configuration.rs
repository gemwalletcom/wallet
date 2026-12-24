use serde::{Deserialize, Serialize};

use crate::known_entries::deserialize_known_entries;
use crate::{AddressStatus, Chain, ChainAddress, WalletId};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WalletConfiguration {
    #[serde(default)]
    pub multi_signature_accounts: Vec<ChainAddress>,
    #[serde(default)]
    pub externally_controlled_accounts: Vec<ChainAddress>,
    #[serde(default, deserialize_with = "deserialize_known_entries")]
    pub accounts: Vec<AccountStatuses>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AccountStatuses {
    pub chain: Chain,
    pub address: String,
    #[serde(deserialize_with = "deserialize_known_entries")]
    pub statuses: Vec<AddressStatus>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WalletConfigurationResult {
    pub wallet_id: WalletId,
    pub configuration: WalletConfiguration,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_accounts_skip_what_this_build_does_not_know() {
        let configuration: WalletConfiguration = serde_json::from_str(include_str!("../testdata/wallet_configuration_accounts.json")).unwrap();

        assert_eq!(
            configuration.accounts,
            vec![AccountStatuses::mock(Chain::Polygon, vec![AddressStatus::SmartAccount7702]), AccountStatuses::mock(Chain::Tron, vec![])]
        );
    }
}
