use async_trait::async_trait;
use chain_traits::{ChainBalances, ChainState, node_check::NodeCheckRecorder};
use std::error::Error;

use gem_client::{Client, Target};
use primitives::{DateTime, NodeSyncStatus, asset_constants::TRON_USDT_TOKEN_ID};

use crate::provider::state_mapper;
use crate::rpc::{TronProvider, target::TronTarget};

#[async_trait]
impl<C: Client> ChainState for TronProvider<C> {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Send + Sync>> {
        Ok(Some(state_mapper::map_chain_id(&self.get_genesis_block_id().await?.block_id)?))
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Send + Sync>> {
        Ok(self.get_block().await?.block_header.raw_data.number)
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Send + Sync>> {
        state_mapper::map_node_status(&self.get_block().await?, DateTime::now())
    }

    async fn record_chain_checks(&self, address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        let recorder = recorder
            .record_timed(&TronTarget::TriggerConstantContract.path(), async {
                self.get_balance_tokens(address.to_string(), vec![TRON_USDT_TOKEN_ID.to_string()])
                    .await
                    .and_then(|balances| balances.into_iter().next().map(|balance| balance.balance.available).ok_or_else(|| "returned no balance".into()))
            })
            .await;
        recorder.record_available_timed(&TronTarget::GetAccountResource.path(), self.get_account_usage(address)).await
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use primitives::Chain;

    use super::*;
    use crate::provider::testkit::create_test_client;

    #[tokio::test]
    async fn test_get_chain_id() {
        let tron_client = create_test_client();

        let chain_id = tron_client.get_chain_id().await.unwrap();

        assert_eq!(chain_id.as_deref(), Some(Chain::Tron.network_id()));
    }

    #[tokio::test]
    async fn test_get_block_latest_number() {
        let tron_client = create_test_client();

        let latest_block = tron_client.get_block_latest_number().await.unwrap();

        assert!(latest_block > 0);
    }

    #[tokio::test]
    async fn test_get_node_status() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let tron_client = create_test_client();
        let node_status = tron_client.get_node_status().await?;

        assert!(node_status.in_sync);
        assert!(node_status.latest_block_number.is_some());
        assert!(node_status.latest_block_number.unwrap_or(0) > 0);

        Ok(())
    }
}
