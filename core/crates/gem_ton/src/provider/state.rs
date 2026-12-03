use async_trait::async_trait;
use chain_traits::{ChainState, node_check::NodeCheckRecorder};
use std::error::Error;

use gem_client::Client;
use primitives::{DateTime, NodeSyncStatus};

use crate::provider::state_mapper;
use crate::rpc::client::TonClient;

#[async_trait]
impl<C: Client> ChainState for TonClient<C> {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        Ok(None)
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        Ok(self.get_master_head().await?.last.seqno)
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
        state_mapper::map_node_status(&self.get_master_head().await?, DateTime::now())
    }

    async fn record_chain_checks(&self, address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        recorder
            .record_timed("/api/v3/jetton/wallets", async { self.get_jetton_wallets(address.to_string()).await.map(|response| response.jetton_wallets.len()) })
            .await
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use chain_traits::ChainState;

    use crate::provider::testkit::*;

    #[tokio::test]
    async fn test_ton_get_block_latest_number() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ton_test_client();
        let latest_block = client.get_block_latest_number().await?;
        println!("Latest block: {}", latest_block);
        assert!(latest_block > 0);
        Ok(())
    }

    #[tokio::test]
    async fn test_get_node_status() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ton_test_client();
        let node_status = client.get_node_status().await?;

        assert!(node_status.in_sync);
        assert!(node_status.latest_block_number.is_some());
        assert!(node_status.latest_block_number.unwrap_or(0) > 0);

        Ok(())
    }
}
