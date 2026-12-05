use async_trait::async_trait;
use chain_traits::{
    ChainBalances, ChainState, ChainToken, ChainTraits,
    node_check::{ChainNodeStatus, NodeCheckRecorder, NodeCheckReport, NodeCheckRequest, record_node_state},
};
use gem_client::Client;
use primitives::NodeSyncStatus;
use std::{error::Error, time::Duration};

use crate::{USDC_TOKEN_MINT, method, models::SingleTransaction, rpc::SolanaProvider};

const GET_ACCOUNT_INFO_CLOCK_CHECK: &str = "getAccountInfo(clock)";
const GET_TOKEN_ACCOUNTS_BY_OWNER_MINT_CHECK: &str = "getTokenAccountsByOwner(mint)";
const GET_TOKEN_ACCOUNTS_BY_OWNER_PROGRAM_ID_CHECK: &str = "getTokenAccountsByOwner(programId)";
const GET_TRANSACTION_PROBE_CHECK: &str = "getTransaction(probe)";
const LATEST_SIGNATURE_LIMIT: usize = 1;

#[async_trait]
impl<C: Client + Clone> ChainTraits for SolanaProvider<C> {
    async fn check_node(&self, request: &NodeCheckRequest, status: &NodeSyncStatus, status_latency: Duration) -> NodeCheckReport {
        ChainNodeStatus::get_node_status(self, request, status, status_latency).await
    }
}

impl<C: Client + Clone> ChainNodeStatus for SolanaProvider<C> {
    async fn get_node_basic_status(&self, status: &NodeSyncStatus, status_latency: Duration, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        record_node_state(self, status, status_latency, Some(self.get_chain().network_id()), recorder, method::GET_GENESIS_HASH, GET_ACCOUNT_INFO_CLOCK_CHECK).await
    }

    async fn get_node_wallet_status(&self, address: &str, transaction_id: Option<&str>, _block_number: u64, recorder: NodeCheckRecorder) -> NodeCheckRecorder {
        let recorder = recorder.record_timed(method::GET_SLOT, self.get_block_latest_number()).await;
        let recorder = recorder
            .record_timed(method::GET_BALANCE, async { self.get_balance_coin(address.to_string()).await.map(|result| result.balance.available) })
            .await;
        let (recorder, signature) = recorder
            .record_value_timed(method::GET_SIGNATURES_FOR_ADDRESS, async {
                let signatures = self.get_signatures_for_address(USDC_TOKEN_MINT, LATEST_SIGNATURE_LIMIT).await?;
                Ok::<_, Box<dyn Error + Send + Sync>>(signatures.into_iter().next().ok_or("no signatures returned")?.signature)
            })
            .await;
        let recorder = match signature {
            Some(signature) => recorder.record_available_timed(method::GET_TRANSACTION, get_transaction(self, &signature)).await,
            None => recorder,
        };
        let recorder = match transaction_id {
            Some(transaction_id) => recorder.record_optional_available_timed(GET_TRANSACTION_PROBE_CHECK, get_transaction(self, transaction_id)).await,
            None => recorder,
        };
        let recorder = recorder
            .record_timed(GET_TOKEN_ACCOUNTS_BY_OWNER_PROGRAM_ID_CHECK, async {
                self.get_balance_assets(address.to_string()).await.map(|assets| assets.map_or(0, |assets| assets.len()))
            })
            .await;
        let recorder = recorder
            .record_timed(GET_TOKEN_ACCOUNTS_BY_OWNER_MINT_CHECK, async {
                self.get_balance_tokens(address.to_string(), vec![USDC_TOKEN_MINT.to_string()]).await.map(|tokens| tokens.len())
            })
            .await;
        let recorder = recorder.record_timed(method::GET_LATEST_BLOCKHASH, async { self.get_latest_blockhash().await.map(|result| result.value.blockhash) }).await;
        let recorder = recorder
            .record_timed(method::GET_RECENT_PRIORITIZATION_FEES, async { self.get_recent_prioritization_fees().await.map(|result| result.len()) })
            .await;
        let recorder = recorder.record_timed(method::GET_EPOCH_INFO, async { self.get_epoch_info().await.map(|result| result.epoch) }).await;
        let recorder = recorder.record_timed(method::GET_VOTE_ACCOUNTS, async { self.get_vote_accounts(false).await.map(|result| result.current.len()) }).await;
        let recorder = recorder.record_timed(method::GET_INFLATION_RATE, async { self.get_inflation_rate().await.map(|result| result.validator) }).await;
        let recorder = recorder
            .record_timed(method::GET_ACCOUNT_INFO, async { self.get_token_data(USDC_TOKEN_MINT.to_string()).await.map(|result| result.symbol) })
            .await;
        recorder
            .record_timed(method::GET_MULTIPLE_ACCOUNTS, async { self.get_multiple_accounts(vec![USDC_TOKEN_MINT.to_string()]).await.map(|result| result.value.len()) })
            .await
    }
}

async fn get_transaction<C: Client + Clone>(provider: &SolanaProvider<C>, signature: &str) -> Result<SingleTransaction, Box<dyn Error + Send + Sync>> {
    Ok(provider.get_transaction(signature).await?.ok_or("transaction not found")?)
}
