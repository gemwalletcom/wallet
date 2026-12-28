use std::error::Error;
use std::sync::Arc;

use chain_providers::ChainProviders;
use config_keys::ConfigKey;
use primitives::AssetBalanceChange;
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
        let (chain, address) = (payload.value.chain, payload.value.address);
        let history = match chain.is_balance_history_supported() {
            true => self.provider.get_balance_changes(chain, address.clone()).await?,
            false => vec![],
        };
        let changes = self
            .repository
            .get_transactions(address.clone())
            .await?
            .iter()
            .flat_map(|transaction| transaction.balance_changes(&address))
            .filter(|change| !change.asset_id.chain.is_balance_history_supported())
            .chain(history)
            .collect::<Vec<_>>();
        let batch_size = self.config.get_usize(ConfigKey::BalanceChangesBatchSize).await?;
        Ok(self.repository.set_balance_changes(address, AssetBalanceChange::combine(changes), batch_size).await?)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use primitives::{Chain, ChainAddress, Transaction, TransactionState};

    use super::*;
    use crate::testkit::{MemoryConfigRepository, MemoryPortfolioRepository, StaticChainProvider};

    #[tokio::test]
    async fn test_consume_reads_each_chain_from_one_source() {
        let swap = Transaction {
            state: TransactionState::Confirmed,
            ..Transaction::mock_swap()
        };
        let received = AssetBalanceChange::mock(Chain::Bitcoin.as_asset_id(), 100, 1_700_000_000);
        let stored_changes = async |chain: Chain| {
            let repository = Arc::new(MemoryPortfolioRepository::default().with_transactions(vec![swap.clone()]));
            let provider = ChainProviders::mock(StaticChainProvider {
                chain,
                balance_changes: vec![received.clone()],
                ..StaticChainProvider::mock()
            });
            let consumer = FetchBalanceChangesConsumer::new(provider, repository.clone(), Arc::new(ConfigCacher::new(Arc::new(MemoryConfigRepository::new()))));

            consumer.consume(ChainAddress::new(chain, swap.from.clone()).into()).await.unwrap();
            repository.stored_changes().into_iter().collect::<HashSet<_>>()
        };
        let sent = swap.balance_changes(&swap.from).into_iter().find(|change| change.asset_id.chain == Chain::Ethereum).unwrap();

        assert_eq!(stored_changes(Chain::Ethereum).await, HashSet::from([sent.clone()]), "bitcoin received in a swap is in its own history");
        assert_eq!(stored_changes(Chain::Bitcoin).await, HashSet::from([sent, received.clone()]));
    }
}
