use std::error::Error;

use num_bigint::BigUint;
use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata, TransactionAssetValue};
use primitives::{Chain, DateTime, Transaction, TransactionState, TransactionType};

use crate::constants::FUNGIBLE_TOKEN_TRANSFER_METHODS;
use crate::models::{BroadcastResult, BroadcastTransaction, ExecutionStatus, Outcome, TransactionAction};

use super::fungible_token::{map_fungible_token_transfers, map_requested_fungible_token_transfers};

pub(in crate::rpc) fn is_transfer(action: &TransactionAction) -> bool {
    match action {
        TransactionAction::Transfer { .. } => true,
        TransactionAction::FunctionCall { function_call } => FUNGIBLE_TOKEN_TRANSFER_METHODS.contains(&function_call.method_name.as_str()),
        TransactionAction::Delegate { delegate } => delegate.delegate_action.actions.iter().any(is_transfer),
        TransactionAction::Other(_) => false,
    }
}

pub(in crate::rpc) fn map_execution_state<'a>(statuses: impl IntoIterator<Item = &'a ExecutionStatus>) -> TransactionState {
    let mut pending = false;
    for status in statuses {
        match status {
            ExecutionStatus::Failure(_) => return TransactionState::Failed,
            ExecutionStatus::NotStarted | ExecutionStatus::Started => pending = true,
            ExecutionStatus::SuccessReceiptId(_) | ExecutionStatus::SuccessValue(_) => {}
        }
    }
    if pending { TransactionState::Pending } else { TransactionState::Confirmed }
}

pub(in crate::rpc) fn map_transaction_result(result: BroadcastResult, block_height: u64, created_at: DateTime) -> Result<Transaction, Box<dyn Error + Send + Sync>> {
    let state = if result.is_executed() {
        map_execution_state(std::iter::once(&result.transaction_outcome.outcome.status).chain(result.receipts_outcome.iter().map(|receipt| &receipt.outcome.status)))
    } else {
        TransactionState::Pending
    };
    let fee = result.fee();
    let receipts = result.receipts_outcome.into_iter().map(|receipt| receipt.outcome).collect();
    map_transaction(result.transaction, receipts, block_height, created_at, state, fee)
}

pub(in crate::rpc) fn map_transaction(transaction: BroadcastTransaction, receipts: Vec<Outcome>, block_height: u64, created_at: DateTime, state: TransactionState, fee: BigUint) -> Result<Transaction, Box<dyn Error + Send + Sync>> {
    let requested_transfers = if state.is_failed() { map_requested_fungible_token_transfers(&transaction) } else { vec![] };
    let asset_transfers = if requested_transfers.is_empty() { map_fungible_token_transfers(&receipts)? } else { requested_transfers };
    let (transfer, transaction_type, metadata) = if let Some((transfer, metadata)) = TransactionAssetTransfersMetadata::first_with_metadata(asset_transfers) {
        (transfer, TransactionType::Transfer, metadata)
    } else {
        let (from, to, actions) = transaction
            .actions
            .iter()
            .find_map(|action| {
                if let TransactionAction::Delegate { delegate } = action {
                    Some((delegate.delegate_action.sender_id.as_str(), delegate.delegate_action.receiver_id.as_str(), delegate.delegate_action.actions.as_slice()))
                } else {
                    None
                }
            })
            .filter(|_| state == TransactionState::Confirmed)
            .unwrap_or((&transaction.signer_id, &transaction.receiver_id, &transaction.actions));
        let mut transfer_deposits = actions
            .iter()
            .filter_map(|action| match action {
                TransactionAction::Transfer { transfer } => Some(&transfer.deposit),
                _ => None,
            })
            .peekable();
        let (transaction_type, value) = if transfer_deposits.peek().is_some() {
            (TransactionType::Transfer, transfer_deposits.map(|deposit| deposit.parse::<BigUint>()).sum::<Result<BigUint, _>>()?)
        } else {
            (
                TransactionType::SmartContractCall,
                actions
                    .iter()
                    .filter_map(|action| match action {
                        TransactionAction::FunctionCall { function_call } => Some(function_call),
                        _ => None,
                    })
                    .map(|function_call| function_call.deposit.parse::<BigUint>())
                    .sum::<Result<BigUint, _>>()?,
            )
        };
        (
            TransactionAssetTransfer {
                asset: TransactionAssetValue::new(Chain::Near.as_asset_id(), value),
                from: from.to_string(),
                to: to.to_string(),
            },
            transaction_type,
            None,
        )
    };
    let mut mapped = Transaction::new(
        transaction.hash,
        transfer.asset.asset_id,
        transfer.from,
        transfer.to,
        None,
        transaction_type,
        state,
        fee,
        Chain::Near.as_asset_id(),
        transfer.asset.value,
        None,
        metadata,
        created_at,
    );
    mapped.block_number = Some(block_height.to_string());
    Ok(mapped)
}

#[cfg(test)]
mod tests {
    use primitives::asset_constants::NEAR_USDT_ASSET_ID;
    use primitives::testkit::json::load_json_rpc_result;
    use serde_json::{Value, json};

    use super::*;

    fn action(value: Value) -> TransactionAction {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn test_is_transfer() {
        assert!(is_transfer(&action(json!({"Transfer": {"deposit": "1"}}))));
        assert!(is_transfer(&action(json!({"FunctionCall": {"method_name": "ft_transfer", "args": "", "deposit": "1"}}))));
        assert!(is_transfer(&action(json!({"FunctionCall": {"method_name": "ft_transfer_call", "args": "", "deposit": "1"}}))));
        assert!(is_transfer(&action(json!({
            "Delegate": {
                "delegate_action": {
                    "sender_id": "sender.near",
                    "receiver_id": "usdt.tether-token.near",
                    "actions": [{"FunctionCall": {"method_name": "ft_transfer", "args": "", "deposit": "1"}}]
                },
                "signature": "ed25519:signature"
            }
        }))));
        assert!(!is_transfer(&action(json!({"FunctionCall": {"method_name": "ft_deposit", "args": "", "deposit": "0"}}))));
        assert!(!is_transfer(&action(json!({"FunctionCall": {"method_name": "execute_intents", "args": "", "deposit": "0"}}))));
        assert!(!is_transfer(&action(json!("CreateAccount"))));
    }

    #[test]
    fn test_map_transaction() {
        let relayed = load_json_rpc_result::<BroadcastResult>(include_str!("../../../testdata/transaction_transfer_pending.json")).transaction;
        let created_at = DateTime::from_timestamp(1786451219);
        let confirmed = Transaction {
            block_number: Some("1".to_string()),
            ..Transaction::new(
                "7ZDa5PRCrpk4bfXbB7AbJVHgykLPW6TdTs3Krw61VrmB".to_string(),
                Chain::Near.as_asset_id(),
                "meryllacher28002.tg".to_string(),
                "game.hot.tg".to_string(),
                None,
                TransactionType::SmartContractCall,
                TransactionState::Confirmed,
                BigUint::ZERO,
                Chain::Near.as_asset_id(),
                BigUint::ZERO,
                None,
                None,
                created_at,
            )
        };

        assert_eq!(map_transaction(relayed.clone(), vec![], 1, created_at, TransactionState::Confirmed, BigUint::ZERO).unwrap(), confirmed);
        assert_eq!(
            map_transaction(relayed, vec![], 1, created_at, TransactionState::Failed, BigUint::ZERO).unwrap(),
            Transaction {
                state: TransactionState::Failed,
                from: "0-relay.hot.tg".to_string(),
                to: "meryllacher28002.tg".to_string(),
                ..confirmed
            }
        );
    }

    fn map_rpc_transaction(result: BroadcastResult) -> Transaction {
        map_transaction_result(result, 230287282, DateTime::from_timestamp(1798004918)).unwrap()
    }

    #[test]
    fn test_map_failed_token_transfer() {
        for (response, from, to, value) in [
            (
                include_str!("../../../testdata/rpc_failed_token_transfer.json"),
                "annen.near",
                "4d6f04ee61654949dd12af9f909f347da4423b94d356c632cd3db2a5b5a0b3b9",
                5_035_070u64,
            ),
            (include_str!("../../../testdata/rpc_failed_token_transfer_call.json"), "collector1.near", "v2.ref-finance.near", 250_319_542),
        ] {
            let transaction = map_rpc_transaction(load_json_rpc_result(response));

            assert_eq!(transaction.state, TransactionState::Failed);
            assert_eq!(transaction.transaction_type, TransactionType::Transfer);
            assert_eq!(transaction.asset_id, NEAR_USDT_ASSET_ID.clone());
            assert_eq!((transaction.from.as_str(), transaction.to.as_str()), (from, to));
            assert_eq!(transaction.value, BigUint::from(value));
            assert_eq!(transaction.metadata, None);
        }
    }

    #[test]
    fn test_map_failed_token_transfer_with_unreadable_request() {
        for args in ["not base64", "eyJyZWNlaXZlcl9pZCI6InYyLnJlZi1maW5hbmNlLm5lYXIiLCJhbW91bnQiOiIzNDAyODIzNjY5MjA5Mzg0NjM0NjMzNzQ2MDc0MzE3NjgyMTE0NTYifQ=="] {
            let mut result = load_json_rpc_result::<BroadcastResult>(include_str!("../../../testdata/rpc_failed_token_transfer_call.json"));
            result.transaction.actions = vec![action(json!({"FunctionCall": {"method_name": "ft_transfer", "args": args, "deposit": "1"}}))];

            let transaction = map_rpc_transaction(result);

            assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
            assert_eq!(transaction.asset_id, Chain::Near.as_asset_id());
        }
    }
}
