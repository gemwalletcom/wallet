use std::error::Error;
use std::sync::Arc;

use chain_providers::ChainProviders;
use config_keys::ConfigKey;
use streamer::{ChainAddressPayload, consumer::MessageConsumer};

use super::repository::Repository;
use crate::ConfigCacher;

pub struct FetchBalanceChangesConsumer {
    provider: ChainProviders,
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
}

impl FetchBalanceChangesConsumer {
    pub(crate) fn new(provider: ChainProviders, repository: Arc<dyn Repository>, config: Arc<ConfigCacher>) -> Self {
        Self { provider, repository, config }
    }
}

impl MessageConsumer<ChainAddressPayload, usize> for FetchBalanceChangesConsumer {
    async fn should_consume(&self, _payload: &ChainAddressPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(true)
    }

    async fn consume(&self, payload: ChainAddressPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let address = payload.value.address;
        let limit = self.config.get_usize(ConfigKey::BalanceChangesRequestLimit).await?;
        let changes = self.provider.get_balance_changes(payload.value.chain, address.clone(), limit).await?;
        let batch_size = self.config.get_usize(ConfigKey::BalanceChangesBatchSize).await?;
        Ok(self.repository.set_balance_changes(address, changes, batch_size).await?)
    }
}

#[cfg(test)]
mod tests {
    use primitives::{AssetBalanceChange, Chain, ChainAddress};

    use super::*;
    use crate::testkit::{MemoryConfigRepository, MemoryPortfolioRepository, StaticChainProvider};

    #[tokio::test]
    async fn test_consume_stores_the_history_the_chain_reports() {
        let received = AssetBalanceChange::mock(Chain::Bitcoin.as_asset_id(), 100, 1_700_000_000);
        let repository = Arc::new(MemoryPortfolioRepository::default());
        let provider = ChainProviders::mock(StaticChainProvider {
            chain: Chain::Bitcoin,
            balance_changes: vec![received.clone()],
            ..StaticChainProvider::mock()
        });
        let consumer = FetchBalanceChangesConsumer::new(provider, repository.clone(), Arc::new(ConfigCacher::new(Arc::new(MemoryConfigRepository::new()))));

        assert_eq!(consumer.consume(ChainAddress::new(Chain::Bitcoin, "address".to_string()).into()).await.unwrap(), 1);
        assert_eq!(repository.stored_changes(), vec![received]);
    }
}
