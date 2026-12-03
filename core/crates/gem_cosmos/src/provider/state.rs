use async_trait::async_trait;
use chain_traits::node_check::NodeCheckRecorder;
use chain_traits::{ChainStaking, ChainState, ChainTransactionLoad};
use std::error::Error;

use gem_client::Client;
use primitives::{Asset, DateTime, NodeSyncStatus, TransactionInputType};

use crate::provider::state_mapper;
use crate::rpc::client::CosmosClient;

#[async_trait]
impl<C: Client> ChainState for CosmosClient<C> {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        Ok(Some(self.get_node_info().await?.default_node_info.network))
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        Ok(self.get_block("latest").await?.block.header.height.parse()?)
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
        let block = self.get_block("latest").await?;
        state_mapper::map_node_status(self.chain, &block.block.header, DateTime::now())
    }

    async fn record_chain_checks(&self, address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        let recorder = if self.chain.as_chain().is_stake_supported() {
            recorder
                .record_timed("get_staking_delegations", async { self.get_staking_delegations(address.to_string()).await.map(|delegations| delegations.len()) })
                .await
        } else {
            recorder
        };
        recorder
            .record_available_timed(
                "get_transaction_fee_rates",
                self.get_transaction_fee_rates(TransactionInputType::Transfer {
                    asset: Asset::from_chain(self.chain.as_chain()),
                }),
            )
            .await
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::create_cosmos_test_client;
    use chain_traits::ChainState;

    #[tokio::test]
    async fn test_get_node_status() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_cosmos_test_client();
        let node_status = client.get_node_status().await?;

        assert!(node_status.in_sync);
        assert!(node_status.latest_block_number.unwrap_or(0) > 0);

        Ok(())
    }
}
