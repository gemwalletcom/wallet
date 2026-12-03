use std::{error::Error, str::FromStr};

use num_bigint::{BigInt, BigUint};
use primitives::{DateTime, TransactionFailureReason};

use super::proto::{
    self, BatchGetObjectsResponse, BatchGetTransactionsResponse, Command, ExecutedTransaction, FunctionDescriptor, GetBalanceResponse, GetCheckpointResponse, GetCoinInfoResponse, GetEpochResponse, GetFunctionResponse, GetObjectResponse,
    GetTransactionResponse, OwnerKind, SimulateTransactionResponse, Timestamp,
};
use crate::models::transaction::{STATUS_FAILURE, STATUS_SUCCESS, SuiStatus, SuiTransaction};
use crate::models::{
    Balance, BalanceChange, Checkpoint, Coin, Digest, Effect, Event, GasObject, GasUsed, InspectCommandResult, InspectEffects, InspectGasUsed, InspectResult, Object, Owner, OwnerObject, Status, SuiCoinMetadata, SuiEffects, SuiObject,
};
use crate::types::{Address, Digest as SuiDigest};

pub(crate) fn map_balance(response: GetBalanceResponse, coin_type: &str) -> Balance {
    let balance = response.balance.unwrap_or_default();
    Balance {
        coin_type: balance.coin_type.unwrap_or_else(|| coin_type.to_string()),
        total_balance: BigInt::from(balance.balance.unwrap_or_default()),
        address_balance: balance.address_balance.unwrap_or_default(),
    }
}

pub(crate) fn map_balances(balances: Vec<proto::balances::Balance>) -> Result<Vec<Balance>, Box<dyn Error + Send + Sync>> {
    balances
        .into_iter()
        .map(|balance| {
            Ok(Balance {
                coin_type: balance.coin_type.ok_or("missing Sui balance coin type")?,
                total_balance: BigInt::from(balance.balance.ok_or("missing Sui balance amount")?),
                address_balance: balance.address_balance.unwrap_or_default(),
            })
        })
        .collect()
}

pub(crate) fn map_coin_metadata(response: GetCoinInfoResponse) -> Result<SuiCoinMetadata, Box<dyn Error + Send + Sync>> {
    let metadata = response.metadata.ok_or("missing Sui coin metadata")?;
    Ok(SuiCoinMetadata {
        decimals: metadata.decimals.unwrap_or_default(),
        name: metadata.name.unwrap_or_default(),
        symbol: metadata.symbol.unwrap_or_default(),
    })
}

pub(crate) fn map_coins(objects: Vec<proto::Object>) -> Result<Vec<Coin>, Box<dyn Error + Send + Sync>> {
    objects
        .into_iter()
        .map(|object| {
            let coin_type = object.object_type.ok_or("missing Sui coin object type")?.trim_start_matches("0x2::coin::Coin<").trim_end_matches('>').to_string();
            let object_id = object.object_id.ok_or("missing Sui coin object id")?;
            let digest = object.digest.ok_or("missing Sui coin digest")?;
            Ok(Coin {
                coin_type,
                balance: object.balance.ok_or("missing Sui coin balance")?,
                object: Object {
                    object_id: Address::from_str(&object_id)?,
                    digest: SuiDigest::from_str(&digest)?,
                    version: object.version.ok_or("missing Sui coin version")?,
                },
            })
        })
        .collect()
}

pub(crate) fn map_object(response: GetObjectResponse) -> Result<SuiObject, Box<dyn Error + Send + Sync>> {
    let object = response.object.ok_or("missing Sui object")?;
    Ok(SuiObject {
        object_id: object.object_id.ok_or("missing Sui object id")?,
        digest: object.digest.ok_or("missing Sui object digest")?,
        version: object.version.ok_or("missing Sui object version")?.to_string(),
    })
}

pub(crate) fn map_batch_objects(response: BatchGetObjectsResponse) -> Result<Vec<proto::Object>, Box<dyn Error + Send + Sync>> {
    response
        .objects
        .into_iter()
        .map(|result| match result {
            proto::GetObjectResult::Object(object) => Ok(*object),
            proto::GetObjectResult::Error(status) => Err(format!("Sui object gRPC error {}: {}", status.code, status.message).into()),
            proto::GetObjectResult::Unknown => Err("missing Sui object result".into()),
        })
        .collect()
}

pub(crate) fn map_function(response: GetFunctionResponse) -> Result<FunctionDescriptor, Box<dyn Error + Send + Sync>> {
    Ok(response.function.ok_or("missing Sui function descriptor")?)
}

pub(crate) fn map_epoch(response: GetEpochResponse) -> Result<proto::Epoch, Box<dyn Error + Send + Sync>> {
    Ok(response.epoch.ok_or("missing Sui epoch")?)
}

pub(crate) fn map_reference_gas_price(response: GetEpochResponse) -> Result<u64, Box<dyn Error + Send + Sync>> {
    Ok(map_epoch(response)?.reference_gas_price.ok_or("missing Sui reference gas price")?)
}

pub(crate) fn map_dry_run(response: SimulateTransactionResponse) -> Result<SuiTransaction, Box<dyn Error + Send + Sync>> {
    let executed = map_simulated_transaction(response)?;
    Ok(SuiTransaction {
        effects: map_sui_effects(executed.effects.as_ref()),
    })
}

pub fn map_simulated_transaction(response: SimulateTransactionResponse) -> Result<ExecutedTransaction, Box<dyn Error + Send + Sync>> {
    response.transaction.ok_or_else(|| "missing simulated transaction".into())
}

pub(crate) fn map_transaction_response(response: GetTransactionResponse) -> Result<Digest, Box<dyn Error + Send + Sync>> {
    map_executed_transaction(response.transaction.ok_or("missing Sui transaction")?)
}

pub(crate) fn map_batch_transactions(response: BatchGetTransactionsResponse) -> Result<Vec<Digest>, Box<dyn Error + Send + Sync>> {
    response
        .transactions
        .into_iter()
        .map(|result| match result {
            proto::GetTransactionResult::Transaction(transaction) => map_executed_transaction(*transaction),
            proto::GetTransactionResult::Error(status) => Err(format!("Sui transaction gRPC error {}: {}", status.code, status.message).into()),
            proto::GetTransactionResult::Unknown => Err("missing Sui transaction result".into()),
        })
        .collect()
}

pub(crate) fn map_checkpoint(response: GetCheckpointResponse) -> Result<Checkpoint, Box<dyn Error + Send + Sync>> {
    let checkpoint = required(response.checkpoint, "missing Sui checkpoint")?;
    let summary = required(checkpoint.summary, "missing Sui checkpoint summary")?;
    let contents = required(checkpoint.contents, "missing Sui checkpoint contents")?;
    let transactions = contents
        .transactions
        .into_iter()
        .map(|transaction| required(transaction.transaction, "missing Sui checkpoint transaction digest"))
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Checkpoint {
        epoch: required(summary.epoch, "missing Sui checkpoint epoch")?.to_string(),
        sequence_number: required(checkpoint.sequence_number, "missing Sui checkpoint sequence number")?.to_string(),
        digest: required(checkpoint.digest, "missing Sui checkpoint digest")?,
        network_total_transactions: required(summary.total_network_transactions, "missing Sui checkpoint network transaction count")?.to_string(),
        previous_digest: summary.previous_digest.unwrap_or_default(),
        timestamp_ms: required(summary.timestamp, "missing Sui checkpoint timestamp")?.millis().to_string(),
        transactions,
    })
}

fn map_executed_transaction(transaction: ExecutedTransaction) -> Result<Digest, Box<dyn Error + Send + Sync>> {
    Ok(Digest {
        digest: transaction.digest.ok_or("missing Sui transaction digest")?,
        sender: transaction.transaction.as_ref().and_then(|transaction| transaction.sender.clone()),
        effects: map_effect(transaction.effects.as_ref()),
        move_call_packages: map_move_call_packages(transaction.transaction.as_ref()),
        balance_changes: Some(transaction.balance_changes.into_iter().map(map_balance_change).collect::<Result<Vec<_>, _>>()?),
        events: transaction.events.map(map_events).unwrap_or_default(),
        timestamp: DateTime::from_timestamp_millis(transaction.timestamp.as_ref().map(Timestamp::millis).unwrap_or_default()),
    })
}

fn map_move_call_packages(transaction: Option<&proto::Transaction>) -> Vec<String> {
    transaction
        .and_then(|transaction| transaction.kind.as_ref())
        .and_then(|kind| kind.programmable_transaction.as_ref())
        .map(|transaction| {
            transaction
                .commands
                .iter()
                .filter_map(|command| match command {
                    Command::MoveCall(call) => call.package.clone(),
                    Command::TransferObjects(_) | Command::SplitCoins(_) | Command::MergeCoins(_) | Command::Publish(_) | Command::MakeMoveVector(_) | Command::Upgrade(_) | Command::Unknown => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn map_effect(effects: Option<&proto::TransactionEffects>) -> Effect {
    let gas_object_owner = effects
        .and_then(|effects| effects.gas_object.as_ref())
        .and_then(|object| object.output_owner.as_ref().or(object.input_owner.as_ref()))
        .map(map_owner)
        .unwrap_or_else(|| Owner::String(String::new()));

    Effect {
        gas_used: map_gas_used(effects.and_then(|effects| effects.gas_used.as_ref())),
        status: Status {
            status: map_status(effects),
            failure_reason: effects.and_then(map_failure_reason),
        },
        gas_object: GasObject { owner: gas_object_owner },
    }
}

fn map_sui_effects(effects: Option<&proto::TransactionEffects>) -> SuiEffects {
    SuiEffects {
        gas_used: map_gas_used(effects.and_then(|effects| effects.gas_used.as_ref())),
        status: SuiStatus {
            status: map_status(effects),
            error: effects.and_then(proto::TransactionEffects::execution_error),
        },
    }
}

fn map_failure_reason(effects: &proto::TransactionEffects) -> Option<TransactionFailureReason> {
    match effects.execution_error_kind()? {
        proto::ExecutionErrorKind::InsufficientGas => Some(TransactionFailureReason::OutOfGas),
        proto::ExecutionErrorKind::Unknown => None,
    }
}

fn map_status(effects: Option<&proto::TransactionEffects>) -> String {
    if effects.is_some_and(proto::TransactionEffects::execution_success) { STATUS_SUCCESS } else { STATUS_FAILURE }.to_string()
}

fn map_gas_used(gas: Option<&proto::GasCostSummary>) -> GasUsed {
    GasUsed {
        computation_cost: BigUint::from(gas.and_then(|gas| gas.computation_cost).unwrap_or_default()),
        storage_cost: BigUint::from(gas.and_then(|gas| gas.storage_cost).unwrap_or_default()),
        storage_rebate: BigUint::from(gas.and_then(|gas| gas.storage_rebate).unwrap_or_default()),
        non_refundable_storage_fee: BigUint::from(gas.and_then(|gas| gas.non_refundable_storage_fee).unwrap_or_default()),
    }
}

fn map_balance_change(change: proto::BalanceChange) -> Result<BalanceChange, Box<dyn Error + Send + Sync>> {
    Ok(BalanceChange {
        owner: Owner::OwnerObject(OwnerObject { address_owner: change.address }),
        coin_type: change.coin_type.ok_or("missing Sui balance change coin type")?,
        amount: change.amount.ok_or("missing Sui balance change amount")?,
    })
}

fn map_events(events: proto::TransactionEvents) -> Vec<Event> {
    events
        .events
        .into_iter()
        .map(|event| Event {
            event_type: event.event_type.unwrap_or_default(),
            parsed_json: event.json,
            package_id: event.package_id.unwrap_or_default(),
        })
        .collect()
}

fn map_owner(owner: &proto::Owner) -> Owner {
    match owner.kind() {
        OwnerKind::Address => Owner::OwnerObject(OwnerObject { address_owner: owner.address.clone() }),
        _ => Owner::String(owner.address.clone().unwrap_or_default()),
    }
}

pub fn map_inspect_result(response: SimulateTransactionResponse) -> InspectResult {
    let effects = response.transaction.as_ref().and_then(|transaction| transaction.effects.as_ref());
    let gas_used = effects.and_then(|effects| effects.gas_used.as_ref());

    InspectResult {
        effects: InspectEffects {
            gas_used: InspectGasUsed {
                computation_cost: gas_used.and_then(|gas| gas.computation_cost).unwrap_or_default(),
                storage_cost: gas_used.and_then(|gas| gas.storage_cost).unwrap_or_default(),
                storage_rebate: gas_used.and_then(|gas| gas.storage_rebate).unwrap_or_default(),
            },
        },
        events: serde_json::Value::Null,
        error: effects.and_then(proto::TransactionEffects::execution_error),
        results: response
            .command_outputs
            .into_iter()
            .map(|output| InspectCommandResult {
                return_values: output
                    .return_values
                    .into_iter()
                    .filter_map(|value| {
                        let value = value.value?;
                        Some((value.value.unwrap_or_default(), value.name.unwrap_or_default()))
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn required<T>(value: Option<T>, message: &'static str) -> Result<T, Box<dyn Error + Send + Sync>> {
    value.ok_or_else(|| message.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SUI_COIN_TYPE;
    use crate::rpc::proto::TransactionEffects;

    #[test]
    fn test_map_coins() {
        let coin = Coin::mock_sui();
        let object = proto::Object {
            object_id: Some(coin.object.object_id.to_string()),
            version: Some(coin.object.version),
            digest: Some(coin.object.digest.to_string()),
            object_type: Some(format!("0x2::coin::Coin<{SUI_COIN_TYPE}>")),
            balance: Some(coin.balance),
            ..Default::default()
        };

        assert_eq!(map_coins(vec![object.clone()]).unwrap(), vec![coin]);
        assert_eq!(map_coins(vec![proto::Object { balance: None, ..object }]).unwrap_err().to_string(), "missing Sui coin balance");
    }

    #[test]
    fn test_map_balance() {
        assert_eq!(
            map_balance(GetBalanceResponse::default(), SUI_COIN_TYPE),
            Balance {
                coin_type: SUI_COIN_TYPE.to_string(),
                total_balance: BigInt::from(0),
                address_balance: 0,
            }
        );
    }

    #[test]
    fn test_map_effect() {
        let reason = |effects: TransactionEffects| map_effect(Some(&effects)).status.failure_reason;

        assert_eq!(reason(TransactionEffects::mock_failed_with_kind(1)), Some(TransactionFailureReason::OutOfGas));
        assert_eq!(reason(TransactionEffects::mock_failed_with_kind(13)), None, "a Move abort stays unexplained");
        assert_eq!(reason(TransactionEffects::mock(true, None)), None);
    }
}
