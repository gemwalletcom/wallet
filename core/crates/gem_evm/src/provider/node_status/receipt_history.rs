use std::fmt::{self, Display, Formatter};
use std::time::Duration;

use chain_traits::node_check::NodeCheckRecorder;
use gem_client::Client;
use primitives::{DAY, MONTH};

use crate::jsonrpc::BlockParameter;
use crate::method;
use crate::rpc::{EthereumProvider, model::Transaction};

const SEARCH_WINDOW_MS: u64 = 60_000;

struct HistoricalReceipt {
    transaction_hash: String,
    block_number: u64,
    age_label: &'static str,
}

impl Display for HistoricalReceipt {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "available at block {}, {} back", self.block_number, self.age_label)
    }
}

pub(super) async fn record_receipt_checks<C: Client + Clone>(provider: &EthereumProvider<C>, recorder: NodeCheckRecorder, latest_block: u64) -> NodeCheckRecorder {
    let (recorder, receipt) = recorder.record_value_timed("eth_getReceipt(history)", get_receipt_at_age(provider, latest_block, DAY, "1 day")).await;
    let recorder = match receipt {
        Some(receipt) => recorder.record_available_timed(method::ETH_GET_TRANSACTION_BY_HASH, get_transaction(provider, &receipt.transaction_hash)).await,
        None => recorder,
    };

    recorder.record_optional_timed("eth_getReceipt(archive)", get_receipt_at_age(provider, latest_block, MONTH * 3, "3 months")).await
}

pub(super) async fn get_transaction<C: Client + Clone>(provider: &EthereumProvider<C>, transaction_hash: &str) -> Result<Transaction, String> {
    provider.get_transaction(transaction_hash).await.map_err(|error| error.to_string())?.ok_or_else(|| "transaction not found".to_string())
}

async fn find_transaction_hash<C: Client + Clone>(provider: &EthereumProvider<C>, latest_block: u64, block_depth: u64) -> Result<String, String> {
    let target_block = latest_block.saturating_sub(block_depth);
    let block_time = u64::from(provider.get_chain().block_time()).max(1);
    let search_blocks = SEARCH_WINDOW_MS.div_ceil(block_time);

    for offset in 0..search_blocks {
        let block_number = target_block.saturating_sub(offset);
        let block = provider
            .get_block(BlockParameter::Number(block_number))
            .await
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("block {block_number} not available"))?;
        if let Some(transaction) = block.transactions.first() {
            return Ok(transaction.hash.clone());
        }
        if block_number == 0 {
            break;
        }
    }
    Err(format!("no transaction found near block {target_block}"))
}

async fn get_receipt<C: Client + Clone>(provider: &EthereumProvider<C>, transaction_hash: &str, missing_error: String) -> Result<u64, String> {
    provider
        .get_transaction_receipt(transaction_hash)
        .await
        .map_err(|error| error.to_string())?
        .map(|receipt| receipt.block_number)
        .ok_or(missing_error)
}

async fn get_receipt_at_age<C: Client + Clone>(provider: &EthereumProvider<C>, latest_block: u64, age: Duration, age_label: &'static str) -> Result<HistoricalReceipt, String> {
    let block_time = u64::from(provider.get_chain().block_time()).max(1);
    let block_depth = age.as_secs().saturating_mul(1_000).div_ceil(block_time).max(1);
    let unavailable = |error| format!("not available: {age_label} back: {error}");
    let transaction_hash = find_transaction_hash(provider, latest_block, block_depth).await.map_err(unavailable)?;
    let block_number = get_receipt(provider, &transaction_hash, "transaction receipt not found".to_string()).await.map_err(unavailable)?;
    Ok(HistoricalReceipt { transaction_hash, block_number, age_label })
}
