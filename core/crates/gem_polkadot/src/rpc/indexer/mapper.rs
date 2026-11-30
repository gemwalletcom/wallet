use std::error::Error;

use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{Chain, DateTime, Transaction, TransactionState, TransactionType};

use super::SubscanTransfer;

pub(super) fn map_transaction(transfers: &[SubscanTransfer]) -> Result<Transaction, Box<dyn Error + Send + Sync>> {
    let asset_transfers = transfers
        .iter()
        .map(|transfer| TransactionAssetTransfer {
            asset_id: Chain::Polkadot.as_asset_id(),
            from: transfer.from.clone(),
            to: transfer.to.clone(),
            value: transfer.amount.clone(),
        })
        .collect();
    let (transfer, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(asset_transfers).ok_or("empty Subscan transfer group")?;
    let subscan_transfer = &transfers[0];
    let state = if subscan_transfer.success { TransactionState::Confirmed } else { TransactionState::Failed };
    Ok(Transaction::new(
        subscan_transfer.hash.clone(),
        transfer.asset_id,
        transfer.from,
        transfer.to,
        None,
        TransactionType::Transfer,
        state,
        subscan_transfer.fee.clone(),
        Chain::Polkadot.as_asset_id(),
        transfer.value,
        None,
        metadata,
        DateTime::from_timestamp(subscan_transfer.block_timestamp),
    ))
}
