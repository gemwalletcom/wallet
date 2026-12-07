use async_trait::async_trait;
use chain_traits::ChainState;
use chain_traits::node_check::NodeCheckRecorder;
use std::error::Error;

use gem_client::{Client, Target};
use primitives::{DateTime, NodeSyncStatus};

use crate::provider::state_mapper;
use crate::rpc::client::StellarClient;
use crate::rpc::target::HorizonTarget;

#[async_trait]
impl<C: Client> ChainState for StellarClient<C> {
    async fn get_block_latest_number(&self) -> Result<u64, Box<dyn Error + Sync + Send>> {
        Ok(self.get_node_status().await?.ingest_latest_ledger as u64)
    }

    async fn get_chain_id(&self) -> Result<Option<String>, Box<dyn Error + Sync + Send>> {
        Ok(Some(self.get_node_status().await?.network_passphrase))
    }

    async fn get_node_status(&self) -> Result<NodeSyncStatus, Box<dyn Error + Sync + Send>> {
        state_mapper::map_node_status(&StellarClient::get_node_status(self).await?, DateTime::now())
    }

    async fn record_chain_checks(&self, _address: &str, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        recorder.record_timed(&HorizonTarget::GetFees.path(), async { self.get_fees().await.map(|fees| fees.fee_charged.min) }).await
    }
}
