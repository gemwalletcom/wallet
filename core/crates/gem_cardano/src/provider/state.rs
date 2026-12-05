use async_trait::async_trait;
use chain_traits::{ChainState, node_check::NodeCheckRecorder};
use std::error::Error;

use gem_client::Client;
use primitives::{DateTime, NodeSyncStatus};

use crate::provider::state_mapper;
use crate::rpc::client::CardanoClient;

#[async_trait]
impl<C: Client> ChainState for CardanoClient<C> {
    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        Ok(Some(self.get_network_magic().await?.genesis.shelley.network_magic.to_string()))
    }

    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        Ok(self.get_tip().await?.cardano.tip.number)
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
        Ok(state_mapper::map_node_status(&self.get_tip().await?, DateTime::now()))
    }

    async fn record_chain_checks(&self, address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        recorder.record_timed("UtxoSetForAddress", async { self.get_utxos(address).await.map(|utxos| utxos.utxos.len()) }).await
    }
}
