use crate::models::{DelegationPoolAddStakeData, DelegationPoolUnlockStakeData, DelegationPoolWithdrawStakeData, Event, Transaction, TransactionPayload, TransactionResponse, fungible_store_change, fungible_store_deposit};
use crate::{
    APTOS_NATIVE_COIN, APTOS_NATIVE_METADATA_ADDRESS, AccountAddress, BLOCK_METADATA_TRANSACTION_TYPE, DELEGATION_POOL_ADD_STAKE_EVENT, DELEGATION_POOL_UNLOCK_STAKE_EVENT, DELEGATION_POOL_WITHDRAW_STAKE_EVENT, FUNGIBLE_ASSET_DEPOSIT_EVENT,
    FUNGIBLE_ASSET_WITHDRAW_EVENT, FUNGIBLE_BATCH_TRANSFER_FUNCTION, FUNGIBLE_TRANSFER_FUNCTION, HYPERION_CONTRACT, STAKE_DEPOSIT_EVENT,
};
use chain_primitives::{BalanceDiff, SwapMapper};
use num_bigint::{BigInt, BigUint};
use num_traits::Zero;
use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{Address, AssetId, Chain, DateTime, SwapProvider, Transaction as PrimitivesTransaction, TransactionState, TransactionSwapReferralFee, TransactionType, swap::APTOS_REFERRAL_ADDRESS};
use std::collections::HashSet;
use std::error::Error;

const PANORA_SWAP_EVENT: &str = "panora_swap";
const PANORA_SWAP_EVENT_ADDRESS: &str = "0x1c3206329806286fd2223647c9f9b130e66baeb6d7224a18c1f642ffe48f3b4c";
const PANORA_SWAP_SUMMARY_EVENT: &str = "PanoraSwapSummaryEvent";
const PANORA_FEE_INTEGRATOR_EVENT: &str = "FeeEventIntegrator";

#[derive(serde::Deserialize)]
struct PanoraSwapSummaryEventData {
    input_token_address: String,
    #[serde(deserialize_with = "serde_serializers::deserialize_biguint_from_str")]
    input_token_amount: BigUint,
    output_token_address: String,
    #[serde(deserialize_with = "serde_serializers::deserialize_biguint_from_str")]
    output_token_amount: BigUint,
}

#[derive(serde::Deserialize)]
struct PanoraFeeIntegratorEventData {
    integrator_address: String,
    token_address: String,
    #[serde(deserialize_with = "serde_serializers::deserialize_biguint_from_str")]
    token_amount: BigUint,
}

fn map_referral_fee(events: &[Event], chain: Chain, sender: &AccountAddress) -> Option<TransactionSwapReferralFee> {
    if *sender == AccountAddress::from_hex(APTOS_REFERRAL_ADDRESS).ok()? {
        return None;
    }
    events
        .iter()
        .filter(|event| event.event_type.contains(PANORA_SWAP_EVENT_ADDRESS) && event.event_type.contains(PANORA_FEE_INTEGRATOR_EVENT))
        .filter_map(|event| serde_json::from_value::<PanoraFeeIntegratorEventData>(event.data.clone()?).ok())
        .find(|data| data.integrator_address == APTOS_REFERRAL_ADDRESS)
        .map(|data| TransactionSwapReferralFee {
            asset_id: map_token_address_to_asset_id(chain, &data.token_address),
            value: data.token_amount,
        })
}

fn map_token_address_to_asset_id(chain: Chain, token_address: &str) -> AssetId {
    let token_id = AccountAddress::from_hex(token_address).map_or_else(|_| token_address.to_string(), |address| address.encode());
    if is_native_aptos(&token_id) { chain.as_asset_id() } else { AssetId::from_token(chain, &token_id) }
}

fn is_native_aptos(token_id: &str) -> bool {
    token_id == APTOS_NATIVE_COIN || AccountAddress::from_hex(token_id).ok() == AccountAddress::from_hex(APTOS_NATIVE_METADATA_ADDRESS).ok()
}

pub fn map_transaction_broadcast(response: &TransactionResponse) -> Result<String, Box<dyn Error + Sync + Send>> {
    if let Some(message) = &response.message {
        return Err(message.clone().into());
    }

    response.hash.clone().ok_or_else(|| "Transaction response missing hash".into())
}

pub fn map_block_range_transactions(transactions: Vec<Transaction>, versions: u64, blocks: u64) -> Result<Vec<Vec<Transaction>>, Box<dyn Error + Sync + Send>> {
    if transactions.len() as u64 != versions {
        return Err(format!("Aptos returned {} of {versions} versions", transactions.len()).into());
    }
    let range = transactions
        .chunk_by(|_, next| next.transaction_type.as_deref() != Some(BLOCK_METADATA_TRANSACTION_TYPE))
        .map(<[Transaction]>::to_vec)
        .collect::<Vec<_>>();
    if range.len() as u64 != blocks {
        return Err(format!("Aptos returned {} of {blocks} blocks", range.len()).into());
    }
    Ok(range)
}

pub fn map_transactions(transactions: Vec<Transaction>) -> Vec<PrimitivesTransaction> {
    let mut transactions = transactions.into_iter().flat_map(map_transaction).collect::<Vec<_>>();

    transactions.sort_by_key(|b| std::cmp::Reverse(b.created_at));
    transactions
}

struct TransactionMeta {
    hash: String,
    sender: AccountAddress,
    state: TransactionState,
    fee: BigUint,
    created_at: DateTime,
}

fn extract_meta(transaction: &Transaction) -> Option<TransactionMeta> {
    let hash = transaction.hash.clone().unwrap_or_default();
    let sender = AccountAddress::from_hex(transaction.sender.as_deref()?).ok()?;
    let state = if transaction.success { TransactionState::Confirmed } else { TransactionState::Failed };
    let gas_used = BigUint::from(transaction.gas_used.unwrap_or_default());
    let gas_unit_price = BigUint::from(transaction.gas_unit_price.unwrap_or_default());
    let fee = gas_used * gas_unit_price;
    Some(TransactionMeta {
        hash,
        sender,
        state,
        fee,
        created_at: transaction.timestamp,
    })
}

fn called_contract(transaction: &Transaction) -> Option<String> {
    transaction.payload.as_ref()?.function.as_deref()?.split("::").next().filter(|address| !address.is_empty()).map(str::to_string)
}

fn map_hyperion_swap(events: &[Event], chain: Chain, owner: &AccountAddress) -> Option<(Vec<BalanceDiff>, Option<TransactionSwapReferralFee>)> {
    let pool_swaps = events.iter().filter_map(Event::hyperion_pool_swap).collect::<Vec<_>>();
    let token_in = pool_swaps.first()?.from_token.inner.clone();
    let token_out = pool_swaps.last()?.to_token.inner.clone();
    let input_store = owner.primary_store(&AccountAddress::from_hex(&token_in).ok()?);
    let output_store = owner.primary_store(&AccountAddress::from_hex(&token_out).ok()?);

    let referral_address = AccountAddress::from_hex(APTOS_REFERRAL_ADDRESS).ok()?;
    let referral_fee = events
        .iter()
        .filter_map(Event::hyperion_third_party_swap)
        .find(|data| *owner != referral_address && AccountAddress::from_hex(&data.third_party_receiver).ok().as_ref() == Some(&referral_address))
        .map(|data| TransactionSwapReferralFee {
            asset_id: map_token_address_to_asset_id(chain, &data.token_in.inner),
            value: data.third_party_fee,
        });

    let balance_diffs = vec![
        BalanceDiff {
            asset_id: map_token_address_to_asset_id(chain, &token_in),
            diff: fungible_store_change(events, &input_store),
        },
        BalanceDiff {
            asset_id: map_token_address_to_asset_id(chain, &token_out),
            diff: fungible_store_change(events, &output_store),
        },
    ];
    Some((balance_diffs, referral_fee))
}

fn map_swap_transaction(transaction: Transaction, events: Vec<Event>, chain: Chain) -> Option<PrimitivesTransaction> {
    let meta = extract_meta(&transaction)?;
    let contract = called_contract(&transaction);
    if contract.as_deref() == Some(HYPERION_CONTRACT) {
        let (balance_diffs, referral_fee) = map_hyperion_swap(&events, chain, &meta.sender)?;
        return build_swap_transaction(meta, contract, chain, &balance_diffs, Some(SwapProvider::Hyperion), referral_fee);
    }
    let referral_fee = map_referral_fee(&events, chain, &meta.sender);

    if let Some(summary) = events
        .iter()
        .find(|event| event.event_type.contains(PANORA_SWAP_EVENT_ADDRESS) && event.event_type.contains(PANORA_SWAP_SUMMARY_EVENT))
        .and_then(|event| event.data.clone())
        .and_then(|data| serde_json::from_value::<PanoraSwapSummaryEventData>(data).ok())
    {
        let from_asset = map_token_address_to_asset_id(chain, &summary.input_token_address);
        let to_asset = map_token_address_to_asset_id(chain, &summary.output_token_address);

        let balance_diffs = vec![
            BalanceDiff {
                asset_id: from_asset,
                diff: -BigInt::from(summary.input_token_amount),
            },
            BalanceDiff {
                asset_id: to_asset,
                diff: BigInt::from(summary.output_token_amount),
            },
        ];

        return build_swap_transaction(meta, contract, chain, &balance_diffs, Some(SwapProvider::Panora), referral_fee);
    }

    let withdraw_event = events.iter().find(|event| event.event_type == FUNGIBLE_ASSET_WITHDRAW_EVENT)?;
    let deposit_event = events.iter().find(|event| event.event_type == FUNGIBLE_ASSET_DEPOSIT_EVENT)?;
    let withdraw_amount = withdraw_event.get_amount()?;
    let deposit_amount = deposit_event.get_amount()?;

    let type_args = transaction.payload.as_ref()?.type_arguments.clone();
    if type_args.len() != 2 {
        return None;
    }

    let from_asset = map_token_address_to_asset_id(chain, &type_args[0]);
    let to_asset = map_token_address_to_asset_id(chain, &type_args[1]);

    let balance_diffs = vec![
        BalanceDiff {
            asset_id: from_asset,
            diff: -BigInt::from(withdraw_amount),
        },
        BalanceDiff {
            asset_id: to_asset,
            diff: BigInt::from(deposit_amount),
        },
    ];

    let provider = events
        .iter()
        .find(|event| event.event_type.contains(PANORA_SWAP_EVENT))
        .and_then(|event| if event.event_type.contains(PANORA_SWAP_EVENT_ADDRESS) { Some(SwapProvider::Panora) } else { None });

    build_swap_transaction(meta, contract, chain, &balance_diffs, provider, referral_fee)
}

fn build_swap_transaction(meta: TransactionMeta, contract: Option<String>, chain: Chain, balance_diffs: &[BalanceDiff], provider: Option<SwapProvider>, referral_fee: Option<TransactionSwapReferralFee>) -> Option<PrimitivesTransaction> {
    let swap = SwapMapper::map_swap(balance_diffs, &BigUint::from(0u8), &chain.as_asset_id(), provider)?.with_referral_fee(referral_fee);
    let asset_id = swap.from_asset.clone();
    let metadata = serde_json::to_value(&swap).ok();
    let to = meta.sender.clone();

    Some(PrimitivesTransaction {
        contract,
        ..build_transaction(meta, asset_id, chain.as_asset_id(), &to, swap.from_value, TransactionType::Swap, metadata)
    })
}

fn build_transaction(meta: TransactionMeta, asset_id: AssetId, fee_asset_id: AssetId, to: &AccountAddress, value: BigUint, transaction_type: TransactionType, metadata: Option<serde_json::Value>) -> PrimitivesTransaction {
    PrimitivesTransaction::new(
        meta.hash,
        asset_id,
        meta.sender.encode(),
        to.encode(),
        None,
        transaction_type,
        meta.state,
        meta.fee,
        fee_asset_id,
        value,
        None,
        metadata,
        meta.created_at,
    )
}

fn map_batch_transfer(meta: TransactionMeta, payload: &TransactionPayload, events: &[Event], chain: Chain) -> Option<PrimitivesTransaction> {
    let asset_address = payload.arguments.first()?.get("inner")?.as_str()?;
    let asset_metadata = AccountAddress::from_hex(asset_address).ok()?;
    let asset_id = map_token_address_to_asset_id(chain, asset_address);
    let recipients: Vec<String> = serde_json::from_value(payload.arguments.get(1)?.clone()).ok()?;
    let mut unique_recipients = HashSet::new();
    let transfers = recipients
        .iter()
        .filter_map(|to| AccountAddress::from_hex(to).ok())
        .filter(|to| unique_recipients.insert(to.clone()))
        .filter_map(|to| Some((to.clone(), fungible_store_change(events, &to.primary_store(&asset_metadata)).to_biguint().filter(|value| !value.is_zero())?)))
        .collect::<Vec<_>>();
    let (to, value) = transfers.first()?.clone();
    let asset_transfers = transfers
        .into_iter()
        .map(|(to, value)| TransactionAssetTransfer {
            asset_id: asset_id.clone(),
            from: meta.sender.encode(),
            to: to.encode(),
            value,
        })
        .collect();
    let (_, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(asset_transfers)?;
    Some(build_transaction(meta, asset_id, chain.as_asset_id(), &to, value, TransactionType::Transfer, metadata))
}

pub fn map_transaction(transaction: Transaction) -> Option<PrimitivesTransaction> {
    let chain = Chain::Aptos;
    let events = transaction.clone().events.unwrap_or_default();
    let meta = extract_meta(&transaction)?;
    let asset_id = chain.as_asset_id();

    if events.iter().any(|event| event.event_type.contains("Swap")) {
        return map_swap_transaction(transaction, events, chain);
    }

    for event in &events {
        let (pool_address, value, transaction_type) = match event.event_type.as_str() {
            DELEGATION_POOL_ADD_STAKE_EVENT => {
                let data: DelegationPoolAddStakeData = serde_json::from_value(event.data.clone()?).ok()?;
                (data.pool_address, data.amount_added, TransactionType::StakeDelegate)
            }
            DELEGATION_POOL_UNLOCK_STAKE_EVENT => {
                let data: DelegationPoolUnlockStakeData = serde_json::from_value(event.data.clone()?).ok()?;
                (data.pool_address, data.amount_unlocked, TransactionType::StakeUndelegate)
            }
            DELEGATION_POOL_WITHDRAW_STAKE_EVENT => {
                let data: DelegationPoolWithdrawStakeData = serde_json::from_value(event.data.clone()?).ok()?;
                (data.pool_address, data.amount_withdrawn, TransactionType::StakeWithdraw)
            }
            _ => continue,
        };
        return Some(build_transaction(meta, asset_id.clone(), asset_id, &AccountAddress::from_hex(&pool_address).ok()?, value, transaction_type, None));
    }

    if let Some(payload) = transaction.payload.as_ref().filter(|payload| payload.function.as_deref() == Some(FUNGIBLE_BATCH_TRANSFER_FUNCTION)) {
        return map_batch_transfer(meta, payload, &events, chain);
    }

    if transaction.transaction_type.as_deref() == Some("user_transaction") && events.len() <= 4 {
        let deposit_event = events.iter().find(|x| x.event_type == STAKE_DEPOSIT_EVENT || x.event_type == FUNGIBLE_ASSET_DEPOSIT_EVENT)?;

        let (transfer_asset_id, to, value) = if deposit_event.event_type == FUNGIBLE_ASSET_DEPOSIT_EVENT {
            let payload = transaction.payload.as_ref()?;
            let (asset_address, to) = match payload.function.as_deref() {
                Some(FUNGIBLE_TRANSFER_FUNCTION) => (payload.arguments.first()?.get("inner")?.as_str()?, payload.arguments.get(1)?.as_str()?),
                _ => (APTOS_NATIVE_METADATA_ADDRESS, payload.arguments.first()?.as_str()?),
            };
            let to = AccountAddress::from_hex(to).ok()?;
            let store = to.primary_store(&AccountAddress::from_hex(asset_address).ok()?);
            (map_token_address_to_asset_id(chain, asset_address), to, fungible_store_deposit(&events, &store)?)
        } else {
            (asset_id.clone(), AccountAddress::from_hex(&deposit_event.guid.account_address).ok()?, deposit_event.get_amount()?)
        };

        return Some(build_transaction(meta, transfer_asset_id, asset_id, &to, value, TransactionType::Transfer, None));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::TransactionResponse;
    use crate::provider::testkit::TEST_TRANSACTION_ID;
    use primitives::TransactionDirection;
    use primitives::asset_constants::{APTOS_USD1_TOKEN_ID, APTOS_USDT_TOKEN_ID};

    fn transaction(json: &str) -> PrimitivesTransaction {
        map_transaction(serde_json::from_str(json).unwrap()).unwrap()
    }

    #[test]
    fn test_map_token_address_to_asset_id() {
        let usd1 = AssetId::from_token(Chain::Aptos, APTOS_USD1_TOKEN_ID);
        let usdc_coin = "0xf22bede237a07e121b56d91a491eb7bcdfd1f5907926a9e58338f964a01b17fa::asset::USDC";

        for (token_address, expected) in [
            (APTOS_USD1_TOKEN_ID, usd1.clone()),
            ("0x5fabd1b12e39967a3c24e91b7b8f67719a6dacee74f3c8b9fb7d93e855437d2", usd1),
            (APTOS_NATIVE_METADATA_ADDRESS, Chain::Aptos.as_asset_id()),
            ("0x000000000000000000000000000000000000000000000000000000000000000a", Chain::Aptos.as_asset_id()),
            (APTOS_NATIVE_COIN, Chain::Aptos.as_asset_id()),
            (usdc_coin, AssetId::from_token(Chain::Aptos, usdc_coin)),
        ] {
            assert_eq!(map_token_address_to_asset_id(Chain::Aptos, token_address), expected, "{token_address}");
        }
    }

    #[test]
    fn test_map_block_range_transactions() {
        let transactions = ["block_metadata_transaction", "user_transaction", "block_epilogue_transaction", "block_metadata_transaction", "block_epilogue_transaction"]
            .map(|transaction_type| serde_json::from_value::<Transaction>(serde_json::json!({"type": transaction_type, "success": true})).unwrap())
            .to_vec();

        let blocks = map_block_range_transactions(transactions.clone(), 5, 2).unwrap();

        assert_eq!(blocks.iter().map(Vec::len).collect::<Vec<_>>(), vec![3, 2]);
        assert_eq!(map_block_range_transactions(transactions.clone(), 6, 2).unwrap_err().to_string(), "Aptos returned 5 of 6 versions");
        assert_eq!(map_block_range_transactions(transactions, 5, 3).unwrap_err().to_string(), "Aptos returned 2 of 3 blocks");
    }

    #[test]
    fn test_map_transaction_broadcast() {
        let response = TransactionResponse {
            hash: Some("0xabc123".to_string()),
            message: None,
            error_code: None,
            vm_error_code: None,
        };
        let invalid: TransactionResponse = serde_json::from_str(include_str!("../../testdata/invalid_transaction_response.json")).unwrap();

        assert_eq!(map_transaction_broadcast(&response).unwrap(), "0xabc123");
        assert_eq!(
            map_transaction_broadcast(&invalid).unwrap_err().to_string(),
            "Invalid transaction: Type: Validation Code: MAX_GAS_UNITS_BELOW_MIN_TRANSACTION_GAS_UNITS"
        );
    }

    #[test]
    fn test_map_transaction_coin_transfer_skips_deposit_outside_recipient_store() {
        let mut transaction: Transaction = serde_json::from_str(include_str!("../../testdata/transaction_near_intent_transfer.json")).unwrap();
        let recipient = AccountAddress::from_hex(transaction.payload.as_ref().unwrap().arguments[0].as_str().unwrap()).unwrap();
        let token_store = recipient.primary_store(&AccountAddress::from_hex(APTOS_USDT_TOKEN_ID).unwrap());
        transaction.events.as_mut().unwrap()[1].data.as_mut().unwrap()["store"] = serde_json::json!(token_store.to_string());

        assert_eq!(map_transaction(transaction), None);
    }

    #[test]
    fn test_map_transaction_by_hash() {
        let mapped = transaction(include_str!("../../testdata/transaction_near_intent_transfer.json"));

        assert_eq!(mapped.hash(), TEST_TRANSACTION_ID);
        assert_eq!(mapped.id.to_string(), format!("aptos_{TEST_TRANSACTION_ID}"));
        assert_eq!(mapped.from, "0xd1a1c1804e91ba85a569c7f018bb7502d2f13d4742d2611953c9c14681af6446");
        assert_eq!(mapped.to, "0x6467997d9c3a5bc9f714e17a168984595ce9bec7350645713a1fe7983a7f5fcc");
        assert_eq!(mapped.value, BigUint::from(2431838058u64));
        assert_eq!(mapped.state, TransactionState::Confirmed);
        assert_eq!(mapped.transaction_type, TransactionType::Transfer);
    }

    #[test]
    fn test_map_transaction_fungible_asset_transfer() {
        assert_eq!(
            transaction(include_str!("../../testdata/transaction_fungible_asset_transfer.json")),
            PrimitivesTransaction::new(
                "0x42fb1bd38596b4f14d103e591fd631987e73fa9666d5d6dd05bed111a2dba0c6".to_string(),
                AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID),
                "0xd35f048a5d1de4299c4aa43e79758f8bb6047b8c7030faf680af4530c40c4ea7".to_string(),
                "0x51c6abe562e755582d268340b2cf0e2d8895a155dc9b7a7fb5465000d62d770b".to_string(),
                None,
                TransactionType::Transfer,
                TransactionState::Confirmed,
                BigUint::from(15_000u32),
                Chain::Aptos.as_asset_id(),
                BigUint::from(14_820_000u32),
                None,
                None,
                DateTime::from_timestamp_micros(1_789_429_930_321_207),
            )
        );
    }

    #[test]
    fn test_map_transaction_short_addresses() {
        assert_eq!(
            transaction(include_str!("../../testdata/transaction_native_transfer_short_recipient.json")),
            PrimitivesTransaction::new(
                "0xa6b594cc4b67f0b58c3128ade2cc36601e0f89be91531746e10923d7aa99d22f".to_string(),
                Chain::Aptos.as_asset_id(),
                "0x6039b81afea1bf4abe9ae284b29b593f16ff47b67e24f3942b11ddb29af06da5".to_string(),
                "0x094fa6cb3006c75c8c47d64c55288f2c07d7f4e22497a995df14479585975de3".to_string(),
                None,
                TransactionType::Transfer,
                TransactionState::Confirmed,
                BigUint::from(541_400u32),
                Chain::Aptos.as_asset_id(),
                BigUint::from(1_000_000u32),
                None,
                None,
                DateTime::from_timestamp_micros(1_796_282_079_156_711),
            )
        );
        assert_eq!(
            transaction(include_str!("../../testdata/transaction_fungible_asset_transfer_short_sender.json")),
            PrimitivesTransaction::new(
                "0x01721595cc04341c2893deb30efacbdb082cb48da7bf1aa15cde74087f9f6745".to_string(),
                AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID),
                "0x0717bb4ee16588a5fed91816ba1a9997ba82b99556eaa5fde66ee5a67deaf86f".to_string(),
                "0x9bb0eda169c10d09c042733125bd43a5ddc16fde27af994b884fd63445ac945d".to_string(),
                None,
                TransactionType::Transfer,
                TransactionState::Confirmed,
                BigUint::from(15_000u32),
                Chain::Aptos.as_asset_id(),
                BigUint::from(79_199_100u32),
                None,
                None,
                DateTime::from_timestamp_micros(1_796_320_202_592_055),
            )
        );
        assert_eq!(
            transaction(include_str!("../../testdata/transaction_fungible_asset_transfer_short_token.json")).asset_id,
            AssetId::from_token(Chain::Aptos, APTOS_USD1_TOKEN_ID)
        );
    }

    #[test]
    fn test_map_transaction_batch_fungible_asset_transfer() {
        let usdt = AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID);
        let sender = "0x9577885192fe855857dfd699ba15ef89e7eac15f770f1d89565d7188339a7fbb";
        let recipients = [
            ("0x868639e25f660315ced59988baad07a5d60007e981d2d593b7833a8645c405ed", 13_000_410u64),
            ("0x4b6ae525d90a098b2b8a713c7c16707c7856da2fc1b6886ea16e7f3b4417c654", 3_900_000),
            ("0xc22d90300d4a120122814068d8df4ab46e57ae0d860419a9b4ef1c9754971ead", 5_492_910),
            ("0xbd033343e300c2394df2328504ed407ef4ba412642c12d22d039d16c52ba2442", 6_900_000),
            ("0xc413089f62438a1fb0fdd210b5e335578d61e69dd8340ea9808272fefe35ce81", 6_399_830_000),
        ];
        let mapped = transaction(include_str!("../../testdata/transaction_batch_fungible_asset_transfer.json"));

        assert_eq!(
            (mapped.asset_id.clone(), mapped.from.as_str(), mapped.to.as_str(), mapped.value.clone()),
            (usdt.clone(), sender, recipients[0].0, BigUint::from(recipients[0].1))
        );
        assert_eq!(
            mapped.asset_transfers_metadata().unwrap().asset_transfers,
            recipients.map(|(to, value)| TransactionAssetTransfer {
                asset_id: usdt.clone(),
                from: sender.to_string(),
                to: to.to_string(),
                value: BigUint::from(value),
            })
        );
        for (to, value) in &recipients[1..] {
            let wallet = mapped.finalize(vec![to.to_string()]);
            assert_eq!(
                (wallet.to.as_str(), wallet.value.clone(), wallet.direction, wallet.metadata),
                (*to, BigUint::from(*value), TransactionDirection::Incoming, None)
            );
        }
    }

    #[test]
    fn test_map_transaction_batch_zero_amount_skips_recipient() {
        let mut transaction: Transaction = serde_json::from_str(include_str!("../../testdata/transaction_batch_fungible_asset_transfer.json")).unwrap();
        transaction.payload.as_mut().unwrap().arguments[2][0] = serde_json::json!("0");
        transaction.events.as_mut().unwrap().drain(..2);

        let mapped = map_transaction(transaction).unwrap();
        let transfers = mapped.asset_transfers_metadata().unwrap().asset_transfers;

        assert_eq!((mapped.to.as_str(), mapped.value.clone()), ("0x4b6ae525d90a098b2b8a713c7c16707c7856da2fc1b6886ea16e7f3b4417c654", BigUint::from(3_900_000u64)));
        assert_eq!(
            transfers.iter().map(|transfer| (transfer.to.as_str(), transfer.value.clone())).collect::<Vec<_>>(),
            [
                ("0x4b6ae525d90a098b2b8a713c7c16707c7856da2fc1b6886ea16e7f3b4417c654", 3_900_000u64),
                ("0xc22d90300d4a120122814068d8df4ab46e57ae0d860419a9b4ef1c9754971ead", 5_492_910),
                ("0xbd033343e300c2394df2328504ed407ef4ba412642c12d22d039d16c52ba2442", 6_900_000),
                ("0xc413089f62438a1fb0fdd210b5e335578d61e69dd8340ea9808272fefe35ce81", 6_399_830_000),
            ]
            .map(|(to, value)| (to, BigUint::from(value)))
        );
    }

    #[test]
    fn test_map_transaction_batch_repeated_recipient() {
        let mut transaction: Transaction = serde_json::from_str(include_str!("../../testdata/transaction_batch_fungible_asset_transfer.json")).unwrap();
        transaction.payload.as_mut().unwrap().arguments[1][1] = serde_json::json!("0x868639E25F660315CED59988BAAD07A5D60007E981D2D593B7833A8645C405ED");

        let mapped = map_transaction(transaction).unwrap();
        let transfers = mapped.asset_transfers_metadata().unwrap().asset_transfers;

        assert_eq!(
            transfers.iter().map(|transfer| transfer.to.as_str()).collect::<Vec<_>>(),
            [
                "0x868639e25f660315ced59988baad07a5d60007e981d2d593b7833a8645c405ed",
                "0xc22d90300d4a120122814068d8df4ab46e57ae0d860419a9b4ef1c9754971ead",
                "0xbd033343e300c2394df2328504ed407ef4ba412642c12d22d039d16c52ba2442",
                "0xc413089f62438a1fb0fdd210b5e335578d61e69dd8340ea9808272fefe35ce81",
            ]
        );
    }

    #[test]
    fn test_map_transaction_batch_native_transfer() {
        assert_eq!(
            transaction(include_str!("../../testdata/transaction_batch_native_transfer.json")),
            PrimitivesTransaction::new(
                "0xbb20d4d4a3877185036586f78beea39607cd480f8bb11e5c3ef5352f2d3865ae".to_string(),
                Chain::Aptos.as_asset_id(),
                "0x9577885192fe855857dfd699ba15ef89e7eac15f770f1d89565d7188339a7fbb".to_string(),
                "0xef63b80162a96a03127f35704bb9f3557bacb2d8327f1328e0274d3f2630d8fd".to_string(),
                None,
                TransactionType::Transfer,
                TransactionState::Confirmed,
                BigUint::from(10_100u32),
                Chain::Aptos.as_asset_id(),
                BigUint::from(4_367_727_073u64),
                None,
                None,
                DateTime::from_timestamp_micros(1_795_838_590_592_490),
            )
        );
    }

    #[test]
    fn test_map_transaction_swap_panora() {
        let mapped = transaction(include_str!("../../testdata/transaction_swap_panora.json"));

        assert_eq!(mapped.id.to_string(), "aptos_0xf1c24162c08b6b8b452c00adad1836d72949902a8701611479d4e49fec0a9e3c");
        assert_eq!(mapped.from, "0x4eb20e735591a85bb58921ef2e6b55c385bba10e817ffe1e02e50deb6c594aef");
        assert_eq!(mapped.to, "0x4eb20e735591a85bb58921ef2e6b55c385bba10e817ffe1e02e50deb6c594aef");
        assert_eq!(mapped.state, TransactionState::Confirmed);
        assert_eq!(mapped.transaction_type, TransactionType::Swap);
        assert_eq!(mapped.contract.as_deref(), Some("0x1c3206329806286fd2223647c9f9b130e66baeb6d7224a18c1f642ffe48f3b4c"));
        assert_eq!(mapped.asset_id, AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID));
        assert_eq!(mapped.fee_asset_id, Chain::Aptos.as_asset_id());
        assert_eq!(mapped.fee, BigUint::from(142_600u32));
        assert!(mapped.metadata.is_some());

        let metadata = mapped.swap_metadata().unwrap();
        assert_eq!(metadata.from_asset, AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID));
        assert_eq!(metadata.from_value, BigUint::from(2346314u64));
        assert_eq!(metadata.to_asset, Chain::Aptos.as_asset_id());
        assert_eq!(metadata.to_value, BigUint::from(120590251u64));
        assert_eq!(metadata.provider.unwrap(), "panora");
        assert_eq!(metadata.referral_fee, None);
    }

    #[test]
    fn test_map_transaction_swap_from_type_arguments() {
        let usdc = "0xf22bede237a07e121b56d91a491eb7bcdfd1f5907926a9e58338f964a01b17fa::asset::USDC";
        let mut transaction: Transaction = serde_json::from_str(include_str!("../../testdata/transaction_swap_panora.json")).unwrap();
        transaction.events.as_mut().unwrap().retain(|event| !event.event_type.contains(PANORA_SWAP_SUMMARY_EVENT));
        transaction.payload.as_mut().unwrap().type_arguments = vec![APTOS_NATIVE_COIN.to_string(), usdc.to_string()];

        let mapped = map_transaction(transaction).unwrap();
        let metadata = mapped.swap_metadata().unwrap();

        assert_eq!(metadata.from_asset, Chain::Aptos.as_asset_id());
        assert_eq!(metadata.from_value, BigUint::from(2346314u64));
        assert_eq!(metadata.to_asset, AssetId::from_token(Chain::Aptos, usdc));
        assert_eq!(metadata.to_value, BigUint::from(83u64));
        assert_eq!(metadata.provider.unwrap(), "panora");
    }

    #[test]
    fn test_map_transaction_swap_panora_referral_fee() {
        let mapped = transaction(include_str!("../../testdata/transaction_swap_panora_referral_fee.json"));

        let metadata = mapped.swap_metadata().unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::Swap);
        assert_eq!(metadata.from_asset, Chain::Aptos.as_asset_id());
        assert_eq!(metadata.from_value, BigUint::from(500000000u64));
        assert_eq!(metadata.to_value, BigUint::from(3782787u64));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionSwapReferralFee {
                asset_id: Chain::Aptos.as_asset_id(),
                value: BigUint::from(1249510u64),
            })
        );
    }

    #[test]
    fn test_map_transaction_swap_hyperion_referral_fee() {
        let mapped = transaction(include_str!("../../testdata/transaction_swap_hyperion_referral_fee.json"));

        let metadata = mapped.swap_metadata().unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::Swap);
        assert_eq!(mapped.contract.as_deref(), Some(HYPERION_CONTRACT));
        assert_eq!(mapped.asset_id, Chain::Aptos.as_asset_id());
        assert_eq!(mapped.value, BigUint::from(100_000_000u64));
        assert_eq!(
            metadata,
            primitives::TransactionSwapMetadata {
                from_asset: Chain::Aptos.as_asset_id(),
                from_value: BigUint::from(100_000_000u64),
                to_asset: AssetId::from_token(Chain::Aptos, APTOS_USDT_TOKEN_ID),
                to_value: BigUint::from(835_326u64),
                provider: Some(SwapProvider::Hyperion.as_ref().to_string()),
                referral_fee: Some(TransactionSwapReferralFee {
                    asset_id: Chain::Aptos.as_asset_id(),
                    value: BigUint::from(500_000u64),
                }),
                reason: None,
                refund: None,
            }
        );
    }

    #[test]
    fn test_map_transaction_stake_delegate() {
        let mapped = transaction(include_str!("../../testdata/transaction_stake_delegate.json"));

        assert_eq!(mapped.id.to_string(), "aptos_0x130cc74c1a768780ca062a97bc833a01dec85b2d315484869559b7cdee4d0e75");
        assert_eq!(mapped.from, "0xc95615aa095c100b18eb6eaa0f0a0f30b9cd96685118a7cbc1a2328a91ca2eda");
        assert_eq!(mapped.to, "0xe5452230b8d5f4a664e33b8ad95354e50da64caaf003f11c0158391e96a4db2c");
        assert_eq!(mapped.value, BigUint::from(1100000000u64));
        assert_eq!(mapped.state, TransactionState::Confirmed);
        assert_eq!(mapped.transaction_type, TransactionType::StakeDelegate);
        assert_eq!(mapped.fee, BigUint::from(142400u64));
    }

    #[test]
    fn test_map_transaction_stake_undelegate() {
        let mapped = transaction(include_str!("../../testdata/transaction_stake_undelegate.json"));

        assert_eq!(mapped.id.to_string(), "aptos_0xef6430bef0e8de7090b2c4bce210adb75d648be4614dcc37232b0d67f819b137");
        assert_eq!(mapped.from, "0x6467997d9c3a5bc9f714e17a168984595ce9bec7350645713a1fe7983a7f5fcc");
        assert_eq!(mapped.to, "0xdb5247f859ce63dbe8940cf8773be722a60dcc594a8be9aca4b76abceb251b8e");
        assert_eq!(mapped.value, BigUint::from(1109984251u64));
        assert_eq!(mapped.state, TransactionState::Confirmed);
        assert_eq!(mapped.transaction_type, TransactionType::StakeUndelegate);
        assert_eq!(mapped.fee, BigUint::from(88400u64));
    }

    #[test]
    fn test_map_transaction_stake_withdraw() {
        assert_eq!(
            transaction(include_str!("../../testdata/transaction_stake_withdraw.json")),
            PrimitivesTransaction::new(
                "0x4603c296ee77e4972351d5c9262fe884f011767a6046562c94e18802704e43da".to_string(),
                Chain::Aptos.as_asset_id(),
                "0x7393c1f923d4e8ce6af21dbc697f84e648d56b9cb8c69939040dc20888e3221d".to_string(),
                "0xdb5247f859ce63dbe8940cf8773be722a60dcc594a8be9aca4b76abceb251b8e".to_string(),
                None,
                TransactionType::StakeWithdraw,
                TransactionState::Confirmed,
                BigUint::from(47_100u32),
                Chain::Aptos.as_asset_id(),
                BigUint::from(1_255_419_289u64),
                None,
                None,
                DateTime::from_timestamp_micros(1_795_246_058_086_814),
            )
        );
    }
}
