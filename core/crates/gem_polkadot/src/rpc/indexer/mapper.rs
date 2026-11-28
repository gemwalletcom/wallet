use std::error::Error;

use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{Chain, DateTime, Transaction, TransactionState, TransactionType};

use super::SubscanTransfer;

pub(super) fn map_transaction(transfers: &[SubscanTransfer]) -> Result<Transaction, Box<dyn Error + Send + Sync>> {
    let transfer = transfers.first().ok_or("empty Subscan transfer group")?;
    let metadata = if transfers.len() > 1 {
        let asset_transfers = transfers
            .iter()
            .map(|transfer| TransactionAssetTransfer {
                asset_id: Chain::Polkadot.as_asset_id(),
                from: transfer.from.clone(),
                to: transfer.to.clone(),
                value: transfer.amount.clone(),
            })
            .collect();
        Some(serde_json::to_value(TransactionAssetTransfersMetadata { asset_transfers })?)
    } else {
        None
    };
    let state = if transfer.success { TransactionState::Confirmed } else { TransactionState::Failed };
    let created_at = DateTime::from_timestamp(transfer.block_timestamp);
    Ok(Transaction::new(
        transfer.hash.clone(),
        Chain::Polkadot.as_asset_id(),
        transfer.from.clone(),
        transfer.to.clone(),
        None,
        TransactionType::Transfer,
        state,
        transfer.fee.clone(),
        Chain::Polkadot.as_asset_id(),
        transfer.amount.clone(),
        None,
        metadata,
        created_at,
    ))
}
