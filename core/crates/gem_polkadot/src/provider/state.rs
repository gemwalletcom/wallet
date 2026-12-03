use async_trait::async_trait;
use chain_traits::ChainState;
use std::error::Error;

use gem_client::Client;
use primitives::{DateTime, NodeSyncStatus};

use crate::provider::state_mapper;
use crate::rpc::PolkadotProvider;

#[async_trait]
impl<C: Client> ChainState for PolkadotProvider<C> {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        Ok(Some(self.get_node_version().await?.chain))
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        Ok(self.get_block_header("head").await?.number)
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
        state_mapper::map_node_status(&self.get_block_head().await?, DateTime::now())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::{PolkadotClient, PolkadotProvider};
    use gem_client::testkit::MockClient;

    #[tokio::test]
    async fn test_get_node_status() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let rpc_client = MockClient::new().with_get(|path| {
            assert_eq!(path, "/v1/blocks/head");
            Ok(include_str!("../../testdata/sidecar_asset_hub_block.json").as_bytes().to_vec())
        });
        let client = PolkadotProvider::new_rpc_only(PolkadotClient::new(rpc_client));

        let status = client.get_node_status().await?;

        assert_eq!(status, NodeSyncStatus::new(false, Some(23625107), Some(23625107)));

        Ok(())
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use primitives::Chain;

    use super::*;
    use crate::provider::testkit::create_polkadot_test_client;

    #[tokio::test]
    async fn test_get_chain_id() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_polkadot_test_client();
        let chain_id = client.get_chain_id().await?;

        assert_eq!(chain_id.as_deref(), Some(Chain::Polkadot.network_id()));
        Ok(())
    }

    #[tokio::test]
    async fn test_get_block_latest_number() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_polkadot_test_client();
        let block_number = client.get_block_latest_number().await?;
        assert!(block_number > 0);
        println!("Latest block: {}", block_number);
        Ok(())
    }
}
