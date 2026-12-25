use std::{error::Error, str::FromStr};

use num_bigint::{BigInt, BigUint};
use primitives::DateTime;

use super::proto::{
    self, BatchGetObjectsResponse, Command, ExecutedTransaction, FunctionDescriptor, GetBalanceResponse, GetCheckpointResponse, GetCoinInfoResponse, GetEpochResponse, GetFunctionResponse, GetObjectResponse, GetTransactionResponse,
    SimulateTransactionResponse, Timestamp,
};
use crate::models::AddressAliases;
use crate::models::transaction::{STATUS_FAILURE, STATUS_SUCCESS, SuiStatus, SuiTransaction};
use crate::models::{Balance, BalanceChange, Coin, Digest, Effect, Event, GasUsed, InspectCommandResult, InspectEffects, InspectGasUsed, InspectResult, Object, Owner, Status, SuiCoinMetadata, SuiEffects, SuiObject};
use crate::types::{Address, Digest as SuiDigest};

const GRPC_STATUS_NOT_FOUND: i32 = 5;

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
        .filter(|object| object.balance != Some(0))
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

pub(crate) fn map_address_signers(address: &Address, response: BatchGetObjectsResponse) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
    let [result] = <[proto::GetObjectResult; 1]>::try_from(response.objects).map_err(|_| "expected one Sui address aliases result")?;
    match result {
        proto::GetObjectResult::Object(object) => {
            let aliases: AddressAliases = object.contents.ok_or("missing Sui address aliases contents")?.deserialize()?;
            if aliases.id != AddressAliases::object_id(address)? {
                return Err("Sui address aliases belong to another address".into());
            }
            if aliases.aliases.is_empty() {
                return Err("empty Sui address aliases".into());
            }
            Ok(aliases.aliases.iter().map(Address::to_string).collect())
        }
        proto::GetObjectResult::Error(status) if status.code == GRPC_STATUS_NOT_FOUND => Ok(vec![address.to_string()]),
        proto::GetObjectResult::Error(status) => Err(format!("Sui address aliases gRPC error {}: {}", status.code, status.message).into()),
        proto::GetObjectResult::Unknown => Err("missing Sui address aliases result".into()),
    }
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

pub(crate) fn map_checkpoint_transactions(response: GetCheckpointResponse) -> Result<Vec<Digest>, Box<dyn Error + Send + Sync>> {
    required(response.checkpoint, "missing Sui checkpoint")?.transactions.into_iter().map(map_executed_transaction).collect()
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
    Effect {
        gas_used: map_gas_used(effects.and_then(|effects| effects.gas_used.as_ref())),
        status: Status { status: map_status(effects) },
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
        owner: Owner { address_owner: change.address },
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
    use crate::models::testkit::TEST_OWNER_ADDRESS;
    use crate::provider::transactions_mapper::map_transaction;
    use primitives::{AssetId, Chain, SwapProvider, TransactionSwapMetadata, TransactionType, asset_constants::SUI_USDC_TOKEN_ID, hex};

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

        let empty = proto::Object { balance: Some(0), ..object.clone() };
        assert_eq!(map_coins(vec![empty.clone()]).unwrap(), vec![]);
        assert_eq!(map_coins(vec![empty, object.clone()]).unwrap(), vec![coin]);
        assert_eq!(map_coins(vec![proto::Object { balance: None, ..object }]).unwrap_err().to_string(), "missing Sui coin balance");
    }

    #[test]
    fn test_map_address_signers() {
        let address = Address::from_str("0x434d9c12d07efd2910ba16f0afe5a9cc40dd4a8c6ba9a96ee10b900682e789df").unwrap();
        let other_address = Address::from_str("0x93f65b8c16c263343bbf66cf9f8eef69cb1dbc92d13f0c331b0dcaeb76b4aab6").unwrap();
        let contents = hex::decode(include_str!("../../testdata/address_aliases_contents.hex").trim()).unwrap();
        let object = |contents: &[u8]| {
            proto::GetObjectResult::Object(Box::new(proto::Object {
                contents: Some(proto::Bcs::new("AddressAliases", contents.to_vec())),
                ..Default::default()
            }))
        };
        let error = |code| proto::GetObjectResult::Error(proto::Status { code, message: "status".to_string() });
        let signers = |address: &Address, objects| map_address_signers(address, BatchGetObjectsResponse { objects });
        let no_aliases = [&contents[..Address::LENGTH], &[0]].concat();

        assert_eq!(
            signers(&address, vec![object(&contents)]).unwrap(),
            vec![
                "0x66b816ed783020ecafb802627afc13d552d7f1235d5ae415ce659a449e15bf05".to_string(),
                "0x33a86fba8fc9aae2067ffc4705108fbf45d76ecacff342eafb32b26030756fb5".to_string()
            ]
        );
        assert_eq!(signers(&address, vec![error(GRPC_STATUS_NOT_FOUND)]).unwrap(), vec![address.to_string()]);
        assert_eq!(signers(&other_address, vec![object(&contents)]).unwrap_err().to_string(), "Sui address aliases belong to another address");
        assert_eq!(signers(&address, vec![error(14)]).unwrap_err().to_string(), "Sui address aliases gRPC error 14: status");
        assert_eq!(signers(&address, vec![object(&no_aliases)]).unwrap_err().to_string(), "empty Sui address aliases");
        assert_eq!(signers(&address, vec![object(&contents), object(&contents)]).unwrap_err().to_string(), "expected one Sui address aliases result");
        assert!(signers(&address, vec![object(&contents[..contents.len() - 1])]).is_err());
        assert!(signers(&address, vec![object(&[contents.as_slice(), &[0]].concat())]).is_err());
        assert!(signers(&address, vec![proto::GetObjectResult::Object(Box::default())]).is_err());
        assert!(signers(&address, vec![proto::GetObjectResult::Unknown]).is_err());
        assert!(signers(&address, vec![]).is_err());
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
    fn test_map_executed_transaction() {
        let transaction = ExecutedTransaction {
            digest: Some("test".to_string()),
            transaction: Some(proto::Transaction {
                sender: Some(TEST_OWNER_ADDRESS.to_string()),
                ..Default::default()
            }),
            effects: Some(proto::TransactionEffects::mock(true, None)),
            events: Some(proto::TransactionEvents::mock("0xcc::pool::SwapEvent")),
            balance_changes: vec![
                proto::BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_COIN_TYPE, -1000),
                proto::BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_USDC_TOKEN_ID, 200),
                proto::BalanceChange::mock("sponsor", SUI_COIN_TYPE, -50),
            ],
            ..Default::default()
        };

        let transaction = map_transaction(map_executed_transaction(transaction).unwrap()).unwrap();

        assert_eq!(
            (transaction.transaction_type.clone(), transaction.from.as_str(), transaction.to.as_str()),
            (TransactionType::Swap, TEST_OWNER_ADDRESS, TEST_OWNER_ADDRESS)
        );
        assert_eq!(
            transaction.swap_metadata().unwrap(),
            TransactionSwapMetadata::new(
                Chain::Sui.as_asset_id(),
                BigUint::from(1000u32),
                AssetId::from_token(Chain::Sui, SUI_USDC_TOKEN_ID),
                BigUint::from(200u32),
                SwapProvider::CetusClmm
            )
        );
    }
}
