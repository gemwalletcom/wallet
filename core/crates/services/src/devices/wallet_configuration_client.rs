use std::collections::HashSet;
use std::error::Error;
use std::sync::Arc;

use super::repository::Repository;
use cacher::CacherClient;
use chain_providers::ChainProviders;
use futures::future::join_all;
use primitives::{AccountStatuses, AddressStatus, Chain, ChainAddress, EVMChain, WalletConfiguration, WalletConfigurationResult, WalletId, WalletType};

const ACCOUNT_CONTROL_CHAINS: [Chain; 7] = [Chain::Tron, Chain::Solana, Chain::Xrp, Chain::Stellar, Chain::Algorand, Chain::Aptos, Chain::Near];

pub struct WalletConfigurationClient {
    repository: Arc<dyn Repository>,
    providers: ChainProviders,
    statuses: CacherClient,
}

impl WalletConfigurationClient {
    pub(crate) fn new(repository: Arc<dyn Repository>, providers: ChainProviders, statuses: CacherClient) -> Self {
        Self { repository, providers, statuses }
    }

    pub async fn get_configuration(&self, device_id: i32, wallet_id: i32, wallet_identifier: WalletId, wallet_type: WalletType) -> Result<WalletConfigurationResult, Box<dyn Error + Send + Sync>> {
        let accounts = match wallet_type.can_sign() {
            true => self.account_statuses(device_id, wallet_id).await?,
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

    async fn account_statuses(&self, device_id: i32, wallet_id: i32) -> Result<Vec<AccountStatuses>, Box<dyn Error + Send + Sync>> {
        Ok(join_all(self.subscribed_addresses(device_id, wallet_id).await?.into_iter().map(|address| async move {
            self.get_statuses(&address).await.map(|statuses| AccountStatuses {
                chain: address.chain,
                address: address.address,
                statuses,
            })
        }))
        .await
        .into_iter()
        .flatten()
        .collect())
    }

    async fn subscribed_addresses(&self, device_id: i32, wallet_id: i32) -> Result<HashSet<ChainAddress>, Box<dyn Error + Send + Sync>> {
        let subscriptions = self.repository.get_wallet_subscriptions(device_id, wallet_id).await?;
        Ok(subscriptions.into_iter().filter(|subscription| has_address_status(subscription.chain)).collect())
    }

    async fn get_statuses(&self, address: &ChainAddress) -> Option<Vec<AddressStatus>> {
        if let Some(statuses) = self.statuses.address_statuses(address).await.ok().flatten() {
            return Some(statuses);
        }

        let statuses = self.providers.get_address_status(address.chain, address.address.clone()).await.ok()?;
        let _ = self.statuses.set_address_statuses(address, &statuses).await;

        Some(statuses)
    }
}

fn has_address_status(chain: Chain) -> bool {
    ACCOUNT_CONTROL_CHAINS.contains(&chain) || EVMChain::from_chain(chain).is_some()
}

fn externally_controlled_accounts(accounts: &[AccountStatuses]) -> Vec<ChainAddress> {
    accounts
        .iter()
        .filter(|account| account.statuses.contains(&AddressStatus::ExternallyControlled))
        .map(|account| ChainAddress::new(account.chain, account.address.clone()))
        .collect()
}
