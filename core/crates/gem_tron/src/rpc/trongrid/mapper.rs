use std::{
    collections::{HashMap, HashSet},
    str::FromStr,
};

use super::model::{TronGridAccount, TronGridAccountTransaction, TronGridInternalTransaction, TronGridInternalTransactionKind, TronGridTokenEvent, TronGridTokenTransaction, TronGridTransaction};
use crate::models::TronContractType;
use crate::provider::transactions_mapper::map_transaction_state;
use chain_traits::TransactionIdRequest;
use num_bigint::{BigInt, BigUint};
use primitives::{AssetBalance, AssetBalanceChange, AssetId, Chain, TransactionState};

pub struct TronGridMapper;

impl TronGridMapper {
    pub fn map_asset_balances(account: TronGridAccount) -> Vec<AssetBalance> {
        account
            .trc20
            .into_iter()
            .flat_map(|trc20_map| {
                trc20_map
                    .into_iter()
                    .map(|(contract_address, balance)| AssetBalance::new(AssetId::from(Chain::Tron, Some(contract_address)), BigUint::from_str(balance.as_str()).unwrap_or_default()))
            })
            .collect()
    }

    pub fn map_balance_changes(
        address: &str,
        account: TronGridAccount,
        transactions: Vec<TronGridAccountTransaction>,
        token_transactions: Vec<TronGridTokenTransaction>,
        internal_transactions: Vec<TronGridInternalTransaction>,
    ) -> Vec<AssetBalanceChange> {
        let coin_changes = transactions.into_iter().filter_map(|transaction| map_transaction_change(address, transaction));
        let token_changes = token_transactions.into_iter().filter_map(|transaction| map_token_change(address, transaction));
        let internal_changes = internal_transactions.into_iter().filter_map(|transaction| map_internal_change(address, transaction));
        let changes = AssetBalanceChange::combine(coin_changes.chain(token_changes).chain(internal_changes));

        let balances = map_balances(account);
        let totals = AssetBalanceChange::totals(&changes);
        changes.into_iter().filter(|change| totals[&change.asset_id] == balances.get(&change.asset_id).cloned().unwrap_or_default()).collect()
    }

    pub fn map_transaction_requests(transactions: Vec<TronGridTransaction>, trc20_transactions: Vec<TronGridTransaction>, limit: usize) -> Vec<TransactionIdRequest> {
        let mut transactions = transactions.into_iter().chain(trc20_transactions).filter(TronGridTransaction::is_supported).collect::<Vec<_>>();
        transactions.sort_unstable_by(|left, right| right.block_timestamp.cmp(&left.block_timestamp).then_with(|| left.transaction_id.cmp(&right.transaction_id)));

        let mut transaction_ids = HashSet::new();
        transactions
            .into_iter()
            .filter(|transaction| transaction_ids.insert(transaction.transaction_id.clone()))
            .take(limit)
            .map(|transaction| TransactionIdRequest::new(Chain::Tron, transaction.transaction_id, None))
            .collect()
    }
}

fn map_balances(account: TronGridAccount) -> HashMap<AssetId, BigInt> {
    let frozen = account.frozen_v2.iter().map(|frozen| frozen.amount);
    let unfrozen = account.unfrozen_v2.iter().map(|unfrozen| unfrozen.unfreeze_amount);
    let coin = frozen.chain(unfrozen).chain([account.balance]).map(BigInt::from).sum::<BigInt>();
    let tokens = TronGridMapper::map_asset_balances(account).into_iter().map(|balance| (balance.asset_id, balance.balance.available.into()));
    tokens.chain([(Chain::Tron.as_asset_id(), coin)]).collect()
}

fn map_transaction_change(address: &str, transaction: TronGridAccountTransaction) -> Option<AssetBalanceChange> {
    let result = transaction.ret.first()?;
    let contract = transaction.raw_data.contract.first()?;
    let value = &contract.parameter.value;
    let owner = value.owner_address.as_deref();
    let state = result.contract_ret.as_deref().map_or(TransactionState::Confirmed, map_transaction_state);
    let moved = match (state, contract.contract_type) {
        (TransactionState::Confirmed, Some(TronContractType::Transfer)) => transfer_change(address, owner, value.to_address.as_deref(), value.amount.unwrap_or_default().into()),
        (TransactionState::Confirmed, Some(TronContractType::TriggerSmart)) => transfer_change(address, owner, value.contract_address.as_deref(), value.call_value.unwrap_or_default().into()),
        (TransactionState::Confirmed, Some(TronContractType::WithdrawBalance)) => transaction.withdraw_amount.into(),
        _ => BigInt::ZERO,
    };
    Some(AssetBalanceChange {
        asset_id: Chain::Tron.as_asset_id(),
        value: moved + transfer_change(address, owner, None, result.fee.into()),
        created_at: transaction.block_timestamp,
    })
}

fn map_token_change(address: &str, transaction: TronGridTokenTransaction) -> Option<AssetBalanceChange> {
    if transaction.event != TronGridTokenEvent::Transfer {
        return None;
    }
    Some(AssetBalanceChange {
        asset_id: AssetId::from_token(Chain::Tron, &transaction.token_info.address?),
        value: transfer_change(address, Some(&transaction.from), Some(&transaction.to), BigInt::from_str(&transaction.value).ok()?),
        created_at: transaction.block_timestamp,
    })
}

fn map_internal_change(address: &str, transaction: TronGridInternalTransaction) -> Option<AssetBalanceChange> {
    let is_payment = !transaction.data.rejected && transaction.data.note != TronGridInternalTransactionKind::Other;
    is_payment.then(|| AssetBalanceChange {
        asset_id: Chain::Tron.as_asset_id(),
        value: transfer_change(address, transaction.from_address.as_deref(), transaction.to_address.as_deref(), transaction.data.call_value.coin.into()),
        created_at: transaction.block_timestamp,
    })
}

fn transfer_change(address: &str, from: Option<&str>, to: Option<&str>, value: BigInt) -> BigInt {
    match (from == Some(address), to == Some(address)) {
        (true, false) => -value,
        (false, true) => value,
        _ => BigInt::ZERO,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_map_transaction_requests() {
        let transactions = vec![TronGridTransaction::mock("native", 30), TronGridTransaction::mock("duplicate", 20), TronGridTransaction::mock("oldest-native", 5)];
        let trc20_transactions = vec![TronGridTransaction::mock("incoming-token", 40), TronGridTransaction::mock("duplicate", 20), TronGridTransaction::mock("older-token", 10)];

        let requests = TronGridMapper::map_transaction_requests(transactions, trc20_transactions, 4);

        assert_eq!(requests.iter().map(|request| request.hash.as_str()).collect::<Vec<_>>(), vec!["incoming-token", "native", "duplicate", "older-token"]);
    }

    #[test]
    fn test_map_transaction_requests_skips_unsupported_contracts() {
        let transactions = [
            ("transfer", "TransferContract"),
            ("delegate", "DelegateResourceContract"),
            ("asset", "TransferAssetContract"),
            ("permission", "AccountPermissionUpdateContract"),
        ]
        .into_iter()
        .map(|(id, contract_type)| {
            let contract = json!({ "type": contract_type, "parameter": { "type_url": "", "value": {} } });
            serde_json::from_value(json!({ "txID": id, "block_timestamp": 1, "raw_data": { "contract": [contract] } })).unwrap()
        })
        .collect();

        let requests = TronGridMapper::map_transaction_requests(transactions, vec![], 1);

        assert_eq!(requests.iter().map(|request| request.hash.as_str()).collect::<Vec<_>>(), vec!["transfer"]);
    }
}
