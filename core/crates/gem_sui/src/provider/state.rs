use std::error::Error;

#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::{ChainState, node_check::NodeCheckRecorder};
#[cfg(feature = "rpc")]
use primitives::{DateTime, NodeSyncStatus};

use crate::provider::state_mapper::{self, map_latest_checkpoint, map_service_chain_identifier};
use crate::rpc::SuiProvider;
use crate::rpc::client::{PATH_GET_EPOCH, PATH_LIST_BALANCES};

#[cfg(feature = "rpc")]
#[async_trait]
impl ChainState for SuiProvider {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        Ok(Some(map_service_chain_identifier(self.get_service_info().await?)?))
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        map_latest_checkpoint(self.get_service_info().await?)
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
        state_mapper::map_node_status(self.get_service_info().await?, DateTime::now())
    }

    async fn record_chain_checks(&self, address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        let recorder = recorder.record_timed(PATH_LIST_BALANCES, async { self.get_all_balances(address.to_string()).await.map(|balances| balances.len()) }).await;
        recorder.record_timed(PATH_GET_EPOCH, self.get_gas_price()).await
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use primitives::Chain;

    use super::*;
    use crate::provider::testkit::*;

    #[tokio::test]
    async fn test_get_chain_id() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let chain_id = client.get_chain_id().await?;

        assert_eq!(chain_id.as_deref(), Some(Chain::Sui.network_id()));
        Ok(())
    }

    #[tokio::test]
    async fn test_get_block_latest_number() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let latest_block = client.get_block_latest_number().await?;
        assert!(latest_block > 0);
        println!("Latest block: {}", latest_block);
        Ok(())
    }

    #[tokio::test]
    async fn test_get_node_status() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let node_status = client.get_node_status().await?;

        assert!(node_status.in_sync);
        assert!(node_status.latest_block_number.is_some());
        assert!(node_status.latest_block_number.unwrap_or(0) > 0);

        Ok(())
    }
}
