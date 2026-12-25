use crate::{AccountStatuses, AddressStatus, Chain, WalletConfiguration, WalletConfigurationResult, WalletId};

impl WalletConfigurationResult {
    pub fn mock(wallet_id: WalletId) -> Self {
        Self {
            wallet_id,
            configuration: WalletConfiguration {
                multi_signature_accounts: vec![],
                externally_controlled_accounts: vec![],
                accounts: vec![],
            },
        }
    }
}

impl AccountStatuses {
    pub fn mock(chain: Chain, statuses: Vec<AddressStatus>) -> Self {
        Self {
            chain,
            address: "address".to_string(),
            statuses,
        }
    }
}
