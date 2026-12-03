use async_trait::async_trait;
use chain_traits::node_check::NodeCheckRecorder;
use chain_traits::{ChainState, ChainTransactionLoad};
use gem_client::Client;
use primitives::{Asset, BitcoinChain, DateTime, NodeSyncStatus, TransactionInputType};
use std::error::Error;

use crate::{models::Address, provider::state_mapper, rpc::client::BitcoinClient};

#[async_trait]
impl<C: Client> ChainState for BitcoinClient<C> {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        let node_info = self.get_node_info().await?;
        Ok(Some(state_mapper::map_chain_id(self.chain, &node_info)?))
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
        let node_info = self.get_node_info().await?;
        Ok(state_mapper::map_node_status(self.chain, &node_info, DateTime::now()))
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        let node_info = self.get_node_info().await?;
        Ok(state_mapper::map_latest_block_number(&node_info))
    }

    async fn record_chain_checks(&self, address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        let recorder = match self.chain {
            BitcoinChain::Bitcoin | BitcoinChain::BitcoinCash | BitcoinChain::Litecoin | BitcoinChain::Doge | BitcoinChain::Dash => {
                recorder
                    .record_available_timed("get_transaction_fee_rates", self.get_transaction_fee_rates(TransactionInputType::Transfer { asset: Asset::from_chain(self.get_chain()) }))
                    .await
            }
            BitcoinChain::Zcash => recorder,
        };
        let address = Address::new(address, self.get_chain()).full();
        recorder.record_timed("utxo", async { state_mapper::map_utxo_count(&self.get_utxos(&address).await?) }).await
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use chain_traits::ChainState;
    use primitives::Chain;

    use crate::provider::testkit::*;

    #[tokio::test]
    async fn test_get_bitcoin_latest_block() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_bitcoin_test_client();
        let block_number = client.get_block_latest_number().await?;

        assert!(block_number > 800_000, "Bitcoin block number should be above 800k, got: {}", block_number);
        println!("Bitcoin latest block: {}", block_number);

        Ok(())
    }

    #[tokio::test]
    async fn test_get_bitcoin_chain_id() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_bitcoin_test_client();
        let chain_id = client.get_chain_id().await?;

        assert_eq!(chain_id.as_deref(), Some(Chain::Bitcoin.network_id()));
        Ok(())
    }

    #[tokio::test]
    async fn test_get_bitcoin_node_status() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_bitcoin_test_client();
        let status = client.get_node_status().await?;

        println!("Bitcoin node status: {:#?}", status);

        assert!(status.in_sync);
        assert!(status.latest_block_number.unwrap_or(0) > 0);
        assert!(status.current_block_number.unwrap_or(0) > 0);
        assert!(status.latest_block_number == status.current_block_number);

        Ok(())
    }
}
