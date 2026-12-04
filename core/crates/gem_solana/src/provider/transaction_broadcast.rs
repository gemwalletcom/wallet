use async_trait::async_trait;
use chain_traits::{ChainTransactionBroadcast, ChainTransactionDecode};
use std::error::Error;

use gem_client::Client;
use primitives::BroadcastOptions;

use crate::{
    provider::{
        BroadcastProvider,
        transaction_broadcast_mapper::{map_transaction_broadcast_error, map_transaction_broadcast_response_from_str},
    },
    rpc::SolanaProvider,
};

#[async_trait]
impl<C: Client + Clone> ChainTransactionBroadcast for SolanaProvider<C> {
    async fn transaction_broadcast(&self, data: String, options: BroadcastOptions) -> Result<String, Box<dyn Error + Sync + Send>> {
        let response = self.broadcast_transaction(data, Some(options.skip_preflight)).await.map_err(map_transaction_broadcast_error)?;
        Ok(response)
    }
}

impl ChainTransactionDecode for BroadcastProvider {
    fn decode_transaction_broadcast(&self, _request: &[u8], response: &str) -> Result<String, Box<dyn Error + Sync + Send>> {
        map_transaction_broadcast_response_from_str(response)
    }
}
