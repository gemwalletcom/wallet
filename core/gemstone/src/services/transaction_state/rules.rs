use primitives::{AssetId, Chain, DateTime, JobConfiguration, PaymentLink, Transaction, TransactionChange, TransactionMetadata, TransactionState, TransactionType, chain_nonce_hold, chain_transaction_timeout, swap_transaction_timeout};

use super::model::{GemPendingTransaction, GemTransactionStateUpdate, TransactionPostProcessing};
use crate::payment::payment_record_hash;
use crate::services::collections::unique;

pub fn destination_chain(transaction: &Transaction, state: TransactionState) -> Option<Chain> {
    (state == TransactionState::InTransit).then(|| transaction.swap_metadata().map(|metadata| metadata.to_asset.chain)).flatten()
}

pub fn poll_configuration(transaction: &Transaction) -> JobConfiguration {
    match transaction.state {
        TransactionState::InTransit => JobConfiguration::swap_in_transit(),
        TransactionState::Pending | TransactionState::Confirmed | TransactionState::Failed | TransactionState::Reverted | TransactionState::Refunded => JobConfiguration::transaction_state(transaction.asset_id.chain),
    }
}

pub fn has_timed_out(transaction: &Transaction, state: TransactionState, now: DateTime) -> bool {
    if state.is_completed() {
        return false;
    }
    let chain = transaction.asset_id.chain;
    let timeout = match state {
        TransactionState::InTransit => swap_transaction_timeout(chain, destination_chain(transaction, state).unwrap_or(chain)),
        TransactionState::Pending | TransactionState::Confirmed | TransactionState::Failed | TransactionState::Reverted | TransactionState::Refunded => chain_transaction_timeout(chain),
    };
    now - transaction.created_at > timeout
}

pub fn post_processing(transaction: &Transaction, previous_state: TransactionState, state: TransactionState) -> Option<TransactionPostProcessing> {
    let entered_transit = previous_state == TransactionState::Pending && state == TransactionState::InTransit;
    if !state.is_completed() && !entered_transit {
        return None;
    }
    let balance_asset_ids = transaction.associated_asset_ids();
    if !state.is_completed() {
        return Some(TransactionPostProcessing { balance_asset_ids, ..Default::default() });
    }
    let mut processing = TransactionPostProcessing { balance_asset_ids, ..Default::default() };
    match transaction.transaction_type {
        TransactionType::StakeDelegate
        | TransactionType::StakeUndelegate
        | TransactionType::StakeRewards
        | TransactionType::StakeRedelegate
        | TransactionType::StakeWithdraw
        | TransactionType::StakeFreeze
        | TransactionType::StakeUnfreeze => {
            processing.stake_chains = unique(transaction.asset_ids().into_iter().map(|asset_id| asset_id.chain));
        }
        TransactionType::EarnDeposit | TransactionType::EarnWithdraw => processing.earn_asset_ids = transaction.asset_ids(),
        TransactionType::TransferNFT => processing.sync_nfts = true,
        _ => {}
    }
    Some(processing)
}

pub fn new_hash(changes: &[TransactionChange]) -> Option<String> {
    changes.iter().find_map(|change| match change {
        TransactionChange::HashChange { new, .. } => Some(new.clone()),
        _ => None,
    })
}

pub fn state_update(state: TransactionState, changes: &[TransactionChange], transaction: &Transaction) -> Result<GemTransactionStateUpdate, serde_json::Error> {
    let mut update = GemTransactionStateUpdate::new(state);
    for change in changes {
        match change {
            TransactionChange::NetworkFee(fee) => update.fee = Some(fee.clone()),
            TransactionChange::Value(value) => update.value = Some(value.clone()),
            TransactionChange::BlockNumber(number) => update.block_number = Some(number.clone()),
            TransactionChange::Metadata(metadata) => update.metadata = Some(metadata_value(metadata)?.to_string()),
            TransactionChange::ConfirmationEtaSeconds(seconds) => update.confirmation_eta_seconds = Some(*seconds),
            TransactionChange::HashChange { .. } => {}
        }
    }
    if update.metadata.is_some() {
        update.asset_ids = Some(updated_transaction(transaction.clone(), changes)?.asset_ids_with_refund());
    }
    Ok(update)
}

pub fn updated_transaction(transaction: Transaction, changes: &[TransactionChange]) -> Result<Transaction, serde_json::Error> {
    let metadata = changes.iter().find_map(|change| match change {
        TransactionChange::Metadata(metadata) => Some(metadata_value(metadata)),
        _ => None,
    });
    Ok(Transaction {
        metadata: metadata.transpose()?.or(transaction.metadata),
        ..transaction
    })
}

fn metadata_value(metadata: &TransactionMetadata) -> Result<serde_json::Value, serde_json::Error> {
    match metadata {
        TransactionMetadata::Swap(swap) => serde_json::to_value(swap),
        TransactionMetadata::Perpetual(perpetual) => serde_json::to_value(perpetual),
        TransactionMetadata::Payment(payment) => serde_json::to_value(payment),
    }
}

pub fn payment_link(transaction: &Transaction) -> Option<PaymentLink> {
    let link = transaction.payment_metadata()?.link;
    (payment_record_hash(&link).as_deref() == Some(transaction.hash())).then_some(link)
}

pub fn pending_nonces(pending: &[GemPendingTransaction], chain: Chain, sender: &str, now: DateTime) -> Vec<u64> {
    pending
        .iter()
        .map(|pending| &pending.transaction)
        .filter(|transaction| transaction.id.chain == chain && transaction.from == sender && payment_link(transaction).is_none() && now - transaction.created_at <= chain_nonce_hold(chain))
        .filter_map(|transaction| transaction.sequence.as_deref()?.parse().ok())
        .collect()
}

pub fn assets_to_enable(transactions: &[Transaction]) -> Vec<AssetId> {
    enableable_assets(transactions.iter().flat_map(Transaction::asset_ids))
}

pub fn refund_assets_to_enable(transaction: &Transaction) -> Vec<AssetId> {
    enableable_assets(transaction.refund_asset_id().into_iter())
}

fn enableable_assets(asset_ids: impl Iterator<Item = AssetId>) -> Vec<AssetId> {
    unique(asset_ids.filter(|asset_id| asset_id.chain != Chain::HyperCore))
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{PaymentMerchant, SwapProvider, TransactionId, TransactionPaymentMetadata, TransactionSwapMetadata, TransactionSwapRefund};
    use std::time::Duration;

    #[test]
    fn test_poll_configuration() {
        let pending = Transaction {
            state: TransactionState::Pending,
            asset_id: AssetId::from_chain(Chain::Solana),
            ..Transaction::mock()
        };
        let in_transit = Transaction {
            state: TransactionState::InTransit,
            ..pending.clone()
        };

        assert_eq!(poll_configuration(&pending), JobConfiguration::transaction_state(Chain::Solana));
        assert_eq!(
            poll_configuration(&in_transit),
            JobConfiguration::swap_in_transit(),
            "a swap in transit asks its provider, not the source network, so it does not follow the block time"
        );
    }

    #[test]
    fn test_pending_nonces() {
        let now = DateTime::now();
        let pending = [GemPendingTransaction::mock_with_sequence(5)];

        assert_eq!(pending_nonces(&[], Chain::Ethereum, "0xfrom", now), Vec::<u64>::new());
        assert_eq!(
            pending_nonces(&[GemPendingTransaction::mock_with_sequence(5), GemPendingTransaction::mock_with_sequence(6)], Chain::Ethereum, "0xfrom", now),
            vec![5, 6]
        );
        assert_eq!(pending_nonces(&pending, Chain::Ethereum, "0xother", now), Vec::<u64>::new(), "every address has its own nonces");
        assert_eq!(pending_nonces(&pending, Chain::SmartChain, "0xfrom", now), Vec::<u64>::new(), "every network has its own nonces");
        assert_eq!(pending_nonces(&pending, Chain::Ethereum, "0xfrom", now + Duration::from_secs(59)), vec![5], "a send holds its nonce for five blocks");
        assert_eq!(
            pending_nonces(&pending, Chain::Ethereum, "0xfrom", now + Duration::from_secs(61)),
            Vec::<u64>::new(),
            "a send still pending after five blocks is stuck or dropped, so the next send takes its nonce to replace it"
        );
        assert_eq!(
            pending_nonces(
                &[GemPendingTransaction {
                    transaction: Transaction::mock(),
                    ..GemPendingTransaction::mock_with_sequence(5)
                }],
                Chain::Ethereum,
                "0xfrom",
                now
            ),
            Vec::<u64>::new(),
            "a record without a nonce counts for nothing"
        );
        assert_eq!(
            pending_nonces(&[GemPendingTransaction::mock_payment_signature_with_sequence(0)], Chain::Ethereum, "0xfrom", now),
            Vec::<u64>::new(),
            "a payment signature uses no nonce, even when the app stored one"
        );
    }

    #[test]
    fn test_payment_link_only_while_the_record_carries_the_payment_id() {
        let mut transaction = Transaction::mock();
        assert_eq!(payment_link(&transaction), None);

        transaction.metadata = Some(serde_json::json!({"fromAsset": "ethereum", "fromValue": "1", "toAsset": "bitcoin", "toValue": "1", "provider": null}));
        assert_eq!(payment_link(&transaction), None);

        let link = PaymentLink::WalletConnectPay { payment_id: "pay_1".to_string() };
        transaction.metadata = Some(
            serde_json::to_value(TransactionPaymentMetadata {
                link: link.clone(),
                merchant: PaymentMerchant::mock(),
            })
            .unwrap(),
        );
        assert_eq!(payment_link(&transaction), None, "a payment with a chain hash is tracked on chain");

        transaction.id = TransactionId::new(Chain::Ethereum, "pay_1".to_string());
        assert_eq!(payment_link(&transaction), Some(link));
    }

    #[test]
    fn test_the_state_update_carries_the_asset_ids_the_new_metadata_moves() {
        let mut transaction = Transaction::mock();
        transaction.transaction_type = TransactionType::Swap;
        transaction.asset_id = AssetId::from_chain(Chain::Ethereum);
        let swap = TransactionSwapMetadata::new(AssetId::from_chain(Chain::Ethereum), 100u32.into(), AssetId::from_chain(Chain::Solana), 200u32.into(), SwapProvider::NearIntents);

        let update = state_update(TransactionState::Confirmed, &[TransactionChange::Metadata(TransactionMetadata::Swap(Box::new(swap)))], &transaction).unwrap();

        let mut asset_ids = update.asset_ids.expect("the swap moved two assets");
        asset_ids.sort_by_key(ToString::to_string);
        assert_eq!(asset_ids, vec![AssetId::from_chain(Chain::Ethereum), AssetId::from_chain(Chain::Solana)]);
        assert_eq!(
            state_update(TransactionState::Confirmed, &[TransactionChange::BlockNumber("1".to_string())], &transaction).unwrap().asset_ids,
            None,
            "an update that leaves the metadata alone moves no assets between rows"
        );
    }

    #[test]
    fn test_a_refund_moves_the_transaction_to_the_returned_asset() {
        let refund_asset_id = AssetId::from_token(Chain::Ethereum, "0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48");
        let refund = |asset_id: AssetId| {
            vec![TransactionChange::Metadata(TransactionMetadata::Swap(Box::new(
                TransactionSwapMetadata::mock().with_refund(Some(TransactionSwapRefund::mock(asset_id))),
            )))]
        };
        let transaction = Transaction {
            state: TransactionState::InTransit,
            ..Transaction::mock_swap()
        };

        let update = state_update(TransactionState::Refunded, &refund(refund_asset_id.clone()), &transaction).unwrap();
        assert!(update.asset_ids.unwrap().contains(&refund_asset_id), "the returned asset lists the swap");

        let updated = updated_transaction(transaction.clone(), &refund(refund_asset_id.clone())).unwrap();
        assert_eq!(refund_assets_to_enable(&updated), vec![refund_asset_id.clone()]);
        assert!(post_processing(&updated, TransactionState::InTransit, TransactionState::Refunded).unwrap().balance_asset_ids.contains(&refund_asset_id));

        let hypercore = updated_transaction(transaction.clone(), &refund(AssetId::from_chain(Chain::HyperCore))).unwrap();
        assert_eq!(refund_assets_to_enable(&hypercore), vec![]);
        assert_eq!(refund_assets_to_enable(&transaction), vec![]);
    }

    #[test]
    fn test_the_state_update_carries_a_confirmed_value() {
        let update = state_update(TransactionState::Confirmed, &[TransactionChange::Value(499_590_000u64.into())], &Transaction::mock()).unwrap();

        assert_eq!(update.value, Some(499_590_000u64.into()));
        assert!(update.has_field_changes());
    }

    #[test]
    fn test_post_processing_stake_chains_are_unique() {
        let mut transaction = Transaction::mock();
        transaction.transaction_type = TransactionType::StakeDelegate;
        transaction.asset_id = AssetId::from_chain(Chain::Ethereum);
        transaction.metadata = Some(serde_json::json!({
            "assetTransfers": [
                { "assetId": "solana", "from": "a", "to": "b", "value": "1" },
                { "assetId": "ethereum_0xdAC17F958D2ee523a2206206994597C13D831ec7", "from": "a", "to": "b", "value": "1" }
            ]
        }));

        let processing = post_processing(&transaction, TransactionState::Pending, TransactionState::Confirmed).unwrap();

        let mut chains = processing.stake_chains.clone();
        chains.sort();
        assert_eq!(processing.stake_chains.len(), 2);
        assert_eq!(chains, vec![Chain::Ethereum, Chain::Solana]);
    }
}
