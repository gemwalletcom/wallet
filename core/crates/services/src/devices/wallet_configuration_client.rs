use std::error::Error;
use std::sync::Arc;

use super::AddressStatusClient;
use super::repository::Repository;
use primitives::{AccountStatuses, AddressStatus, ChainAddress, WalletConfiguration, WalletConfigurationResult, WalletId, WalletType};

pub struct WalletConfigurationClient {
    repository: Arc<dyn Repository>,
    address_statuses: AddressStatusClient,
}

impl WalletConfigurationClient {
    pub(crate) fn new(repository: Arc<dyn Repository>, address_statuses: AddressStatusClient) -> Self {
        Self { repository, address_statuses }
    }

    pub async fn get_configuration(&self, device_id: i32, wallet_id: i32, wallet_identifier: WalletId, wallet_type: WalletType) -> Result<WalletConfigurationResult, Box<dyn Error + Send + Sync>> {
        let accounts = match wallet_type.can_sign() {
            true => self.address_statuses.get_statuses(self.repository.get_wallet_subscriptions(device_id, wallet_id).await?).await,
            false => vec![],
        };
        let externally_controlled_accounts = externally_controlled_accounts(&accounts);
        Ok(WalletConfigurationResult {
            wallet_id: wallet_identifier,
            configuration: WalletConfiguration {
                multi_signature_accounts: externally_controlled_accounts.clone(),
                externally_controlled_accounts,
                accounts,
            },
        })
    }
}

fn externally_controlled_accounts(accounts: &[AccountStatuses]) -> Vec<ChainAddress> {
    accounts
        .iter()
        .filter(|account| account.statuses.contains(&AddressStatus::ExternallyControlled))
        .map(|account| ChainAddress::new(account.chain, account.address.clone()))
        .collect()
}
