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
        Ok(state_mapper::map_chain_id(&self.get_master_head().await?))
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

#[cfg(test)]
mod tests {
    use chain_traits::ChainState;
    use primitives::Chain;

    use crate::rpc::client::TonClient;

    #[tokio::test]
    async fn test_get_chain_id() {
        let client = TonClient::mock_with_get("/api/v3/masterchainInfo", include_bytes!("../../testdata/masterchain_info_mainnet.json"));
        assert_eq!(client.get_chain_id().await.unwrap().as_deref(), Some(Chain::Ton.network_id()));

        let client = TonClient::mock_with_get("/api/v3/masterchainInfo", include_bytes!("../../testdata/masterchain_info_testnet.json"));
        assert_eq!(client.get_chain_id().await.unwrap().as_deref(), Some("-3"));
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use chain_traits::ChainState;
    use primitives::Chain;

    use crate::provider::testkit::*;

    #[tokio::test]
    async fn test_ton_get_chain_id() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ton_test_client();
        let chain_id = client.get_chain_id().await?;

        assert_eq!(chain_id.as_deref(), Some(Chain::Ton.network_id()));
        Ok(())
    }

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
