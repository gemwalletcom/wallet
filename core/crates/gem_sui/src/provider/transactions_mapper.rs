use crate::models::{BalanceChange, Digest, Event, EventStake, EventUnstake, GasUsed, STATUS_SUCCESS, TransactionBlocks};
use crate::types::Address;
use crate::{DEEPBOOK_ORDER_FILLED_EVENT, SUI_COIN_TYPE, SUI_STAKE_EVENT, SUI_UNSTAKE_EVENT, full_coin_type, sui_framework_package_address};
use chain_primitives::{BalanceDiff, SwapMapper};
use num_bigint::{BigUint, Sign};
use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{
    AssetId, SwapProvider, Transaction, TransactionSmartContractMetadata, TransactionState, TransactionStateDetails, TransactionSwapMetadata, TransactionSwapReferralFee, TransactionType, chain::Chain, swap::SUI_REFERRAL_ADDRESS,
};

const CHAIN: Chain = Chain::Sui;

pub fn get_fee(gas_used: GasUsed) -> BigUint {
    let computation_cost = gas_used.computation_cost;
    let storage_cost = gas_used.storage_cost;
    let storage_rebate = gas_used.storage_rebate;

    let cost = computation_cost.clone() + storage_cost.clone();
    if storage_rebate >= cost {
        return BigUint::from(0u32);
    }
    computation_cost + storage_cost - storage_rebate
}

pub fn map_transaction(transaction: Digest) -> Option<Transaction> {
    let chain = CHAIN;
    let balance_changes = transaction.balance_changes.unwrap_or_default();
    let effects = transaction.effects.clone();
    let hash = transaction.digest.clone();
    let fee = get_fee(effects.gas_used.clone());
    let created_at = transaction.timestamp;
    let state = if effects.status.status == STATUS_SUCCESS { TransactionState::Confirmed } else { TransactionState::Failed };
    let owner = effects.gas_object.owner.get_address_owner();

    let (asset_id, from, to, transaction_type, value, metadata) = map_transaction_type(&transaction.events, &transaction.move_call_packages, &balance_changes, &owner, transaction.sender.as_deref(), &fee)?;
    let contract = match transaction_type {
        TransactionType::Swap => called_contract(&transaction.events, &transaction.move_call_packages),
        _ => None,
    };

    let state_details = effects.status.failure_reason.map(TransactionStateDetails::failed);
    Some(Transaction::new(hash, asset_id, from, to, contract, transaction_type, state, fee, chain.as_asset_id(), value, None, metadata, created_at).with_state_details(state_details))
}

fn map_transaction_type(
    events: &[Event],
    move_call_packages: &[String],
    balance_changes: &[BalanceChange],
    owner: &Option<String>,
    sender: Option<&str>,
    fee: &BigUint,
) -> Option<(AssetId, String, String, TransactionType, BigUint, Option<serde_json::Value>)> {
    let chain = CHAIN;

    if events.is_empty() && balance_changes.len() >= 2 {
        let (transfer, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(map_asset_transfers(balance_changes, fee, sender)?)?;
        return Some((transfer.asset_id, transfer.from, transfer.to, TransactionType::Transfer, transfer.value, metadata));
    }

    if let Some(event) = single_event(events, SUI_STAKE_EVENT) {
        let event_json = event.parsed_json.clone()?;
        let stake = serde_json::from_value::<EventStake>(event_json).ok()?;
        return Some((chain.as_asset_id(), stake.staker_address, stake.validator_address, TransactionType::StakeDelegate, stake.amount, None));
    }

    if let Some(provider) = swap_provider(events)
        && let Some(owner) = owner.clone()
        && let Some(swap) = map_owner_swap(balance_changes, &owner, fee, provider)
    {
        let swap = swap.with_referral_fee(map_referral_fee(balance_changes, &owner));
        let asset_id = swap.from_asset.clone();
        return Some((asset_id, owner.clone(), owner, TransactionType::Swap, swap.from_value.clone(), serde_json::to_value(&swap).ok()));
    }

    if let Some(event) = single_event(events, SUI_UNSTAKE_EVENT) {
        let event_json = event.parsed_json.clone()?;
        let stake = serde_json::from_value::<EventUnstake>(event_json).ok()?;
        return Some((chain.as_asset_id(), stake.staker_address, stake.validator_address, TransactionType::StakeUndelegate, stake.principal_amount, None));
    }

    if !events.is_empty() {
        let method_name = events.first()?.event_type.rsplit("::").nth(1)?.to_string();
        let metadata = TransactionSmartContractMetadata { method_name };
        let owner = owner.clone()?;
        let contract = called_contract(events, move_call_packages);
        return Some((
            chain.as_asset_id(),
            owner.clone(),
            contract.unwrap_or(owner),
            TransactionType::SmartContractCall,
            BigUint::from(0u32),
            serde_json::to_value(metadata).ok(),
        ));
    }

    None
}

fn swap_provider(events: &[Event]) -> Option<SwapProvider> {
    if events.iter().any(|event| event.event_type.contains("Swap")) {
        Some(SwapProvider::CetusClmm)
    } else if events.iter().any(|event| type_tag_matches(&event.event_type, DEEPBOOK_ORDER_FILLED_EVENT)) {
        Some(SwapProvider::DeepbookV3)
    } else {
        None
    }
}

fn map_owner_swap(balance_changes: &[BalanceChange], owner: &str, fee: &BigUint, provider: SwapProvider) -> Option<TransactionSwapMetadata> {
    let owner_balance_changes: Vec<_> = balance_changes.iter().filter(|x| x.owner.get_address_owner().as_deref() == Some(owner)).cloned().collect();
    match owner_balance_changes.len() {
        2 => map_swap_from_balance_changes(owner_balance_changes, fee, provider),
        3 => map_swap_from_balance_changes(owner_balance_changes.into_iter().filter(|x| !is_native_sui(&x.coin_type)).collect(), fee, provider),
        _ => None,
    }
}

fn called_contract(events: &[Event], move_call_packages: &[String]) -> Option<String> {
    primary_contract(move_call_packages.iter().map(String::as_str)).or_else(|| primary_contract(events.iter().map(|event| event.package_id.as_str())))
}

fn primary_contract<'a>(contracts: impl IntoIterator<Item = &'a str>) -> Option<String> {
    let mut first = None;
    for contract in contracts {
        if contract.is_empty() {
            continue;
        }
        if first.is_none() {
            first = Some(contract);
        }
        if !is_sui_framework_package(contract) {
            return Some(contract.to_string());
        }
    }
    first.map(ToString::to_string)
}

fn is_sui_framework_package(package: &str) -> bool {
    package.parse::<Address>().is_ok_and(|address| address == sui_framework_package_address())
}

fn map_asset_transfers(balance_changes: &[BalanceChange], fee: &BigUint, sender: Option<&str>) -> Option<Vec<TransactionAssetTransfer>> {
    let has_outgoing = |coin_type: &str| outgoing_changes(balance_changes, coin_type).next().is_some();
    balance_changes
        .iter()
        .filter(|change| change.amount.sign() == Sign::Plus)
        .filter(|change| has_outgoing(&change.coin_type) || change.owner.get_address_owner().as_deref() != sender)
        .map(|to_change| {
            let (coin_type, from) = if has_outgoing(&to_change.coin_type) {
                let from_change = single(outgoing_changes(balance_changes, &to_change.coin_type)).or_else(|| select_native_transfer_source(balance_changes, to_change, fee))?;
                (&from_change.coin_type, from_change.owner.get_address_owner()?)
            } else {
                (&to_change.coin_type, sender?.to_string())
            };
            Some(TransactionAssetTransfer {
                asset_id: map_asset_id(coin_type),
                from,
                to: to_change.owner.get_address_owner()?,
                value: to_change.amount.magnitude().clone(),
            })
        })
        .collect()
}

fn single<T>(mut values: impl Iterator<Item = T>) -> Option<T> {
    let value = values.next()?;
    values.next().is_none().then_some(value)
}

fn outgoing_changes<'a>(balance_changes: &'a [BalanceChange], coin_type: &'a str) -> impl Iterator<Item = &'a BalanceChange> + 'a {
    balance_changes.iter().filter(move |change| change.amount.sign() == Sign::Minus && type_tag_matches(&change.coin_type, coin_type))
}

fn select_native_transfer_source<'a>(balance_changes: &'a [BalanceChange], to_change: &'a BalanceChange, fee: &BigUint) -> Option<&'a BalanceChange> {
    if !is_native_sui(&to_change.coin_type) {
        return None;
    }

    let amount = to_change.amount.magnitude().clone();
    outgoing_changes(balance_changes, &to_change.coin_type)
        .find(|change| change.amount.magnitude() == &amount)
        .or_else(|| {
            let amount_with_fee = amount + fee;
            outgoing_changes(balance_changes, &to_change.coin_type).find(|change| change.amount.magnitude() == &amount_with_fee)
        })
        .or_else(|| outgoing_changes(balance_changes, &to_change.coin_type).max_by(|left, right| left.amount.magnitude().cmp(right.amount.magnitude())))
}

pub fn map_swap_from_balance_changes(balance_changes: Vec<BalanceChange>, fee: &BigUint, provider: SwapProvider) -> Option<TransactionSwapMetadata> {
    let balance_diffs: Vec<BalanceDiff> = balance_changes
        .into_iter()
        .map(|change| BalanceDiff {
            asset_id: map_asset_id(&change.coin_type),
            diff: change.amount,
        })
        .collect();

    let native_asset_id = Chain::Sui.as_asset_id();
    SwapMapper::map_swap(&balance_diffs, fee, &native_asset_id, Some(provider))
}

fn map_referral_fee(balance_changes: &[BalanceChange], owner: &str) -> Option<TransactionSwapReferralFee> {
    if owner == SUI_REFERRAL_ADDRESS {
        return None;
    }
    balance_changes
        .iter()
        .find(|change| change.owner.get_address_owner().as_deref() == Some(SUI_REFERRAL_ADDRESS) && change.amount.sign() == Sign::Plus)
        .map(|change| TransactionSwapReferralFee {
            asset_id: map_asset_id(&change.coin_type),
            value: change.amount.magnitude().clone(),
        })
}

pub fn map_asset_id(coin_type: &str) -> AssetId {
    if is_native_sui(coin_type) { Chain::Sui.as_asset_id() } else { AssetId::from_token(Chain::Sui, coin_type) }
}

fn is_native_sui(coin_type: &str) -> bool {
    type_tag_matches(coin_type, SUI_COIN_TYPE)
}

fn single_event<'a>(events: &'a [Event], event_type: &str) -> Option<&'a Event> {
    let [event] = events else {
        return None;
    };
    type_tag_matches(&event.event_type, event_type).then_some(event)
}

fn type_tag_matches(value: &str, expected: &str) -> bool {
    full_coin_type(value) == full_coin_type(expected)
}

pub fn map_transaction_blocks(transaction_blocks: TransactionBlocks) -> Vec<Transaction> {
    transaction_blocks.data.into_iter().flat_map(map_transaction).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::testkit::TEST_OWNER_ADDRESS;
    use crate::provider::testkit::TEST_TRANSACTION_ID;
    use crate::{SUI_COIN_TYPE_FULL, SUI_STAKE_EVENT, SUI_UNSTAKE_EVENT};
    use num_bigint::BigUint;
    use primitives::asset_constants::SUI_USDC_TOKEN_ID;
    use serde_json::json;

    const RECIPIENT_ADDRESS: &str = "0x9d6b98b18fd26b5efeec68d020dcf1be7a94c2c315353779bc6b3aed44188ddf";
    const SPONSORED_TRANSFER_SENDER_ADDRESS: &str = "0x00ea18889868519abd2f238966cab9875750bb2859ed3a34debec37781520138";
    const VALIDATOR_ADDRESS: &str = "0xbba318294a51ddeafa50c335c8e77202170e1f272599a2edc40592100863f638";
    const TOKEN_A: &str = "0x00000000000000000000000000000000000000000000000000000000000000aa::coin::AAA";
    const TOKEN_B: &str = "0x00000000000000000000000000000000000000000000000000000000000000bb::coin::BBB";

    #[test]
    fn test_get_fee() {
        let gas_used = |computation_cost: u64, storage_cost: u64, storage_rebate: u64| GasUsed {
            computation_cost: BigUint::from(computation_cost),
            storage_cost: BigUint::from(storage_cost),
            storage_rebate: BigUint::from(storage_rebate),
            non_refundable_storage_fee: BigUint::from(0u32),
        };

        assert_eq!(get_fee(gas_used(750_000, 2_000_000, 1_000_000)), BigUint::from(1_750_000u32));
        assert_eq!(get_fee(gas_used(750_000, 988_000, 1_738_000)), BigUint::from(0u32));
        assert_eq!(get_fee(gas_used(110_000, 988_000, 1_956_240)), BigUint::from(0u32), "a rebate larger than the cost is no fee, never negative");
    }

    #[test]
    fn test_map_smart_contract_call() {
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/transfer_token_contract.json")).unwrap();
        let transaction = map_transaction(digest).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(transaction.value, BigUint::from(0u64));

        let metadata: TransactionSmartContractMetadata = serde_json::from_value(transaction.metadata.unwrap()).unwrap();
        assert_eq!(metadata.method_name, "timevy_tipping");
    }

    #[test]
    fn test_map_swap_referral_fee() {
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/swap_cetus_referral_fee.json")).unwrap();
        let transaction = map_transaction(digest).unwrap();
        let metadata = transaction.swap_metadata().unwrap();
        let usdc = AssetId::from_token(Chain::Sui, "0xdba34672e30cb065b1f93e3ab55318768fd6fef66c15942c9f7cb846e2f900e7::usdc::USDC");

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(metadata.from_asset, usdc);
        assert_eq!(metadata.from_value, BigUint::from(33679241592u64));
        assert_eq!(metadata.to_value, BigUint::from(1061434029367596u64));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionSwapReferralFee {
                asset_id: usdc,
                value: BigUint::from(168396207u64),
            })
        );
    }

    #[test]
    fn test_map_deepbook_swap() {
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/swap_deepbook.json")).unwrap();
        assert_eq!(digest.events.iter().filter(|event| event.event_type == DEEPBOOK_ORDER_FILLED_EVENT).count(), 1);

        let transaction = map_transaction(digest).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(
            transaction.swap_metadata().unwrap(),
            TransactionSwapMetadata::new(
                Chain::Sui.as_asset_id(),
                BigUint::from(495923950000u64),
                AssetId::from_token(Chain::Sui, SUI_USDC_TOKEN_ID),
                BigUint::from(491263430u64),
                SwapProvider::DeepbookV3
            )
        );
    }

    #[test]
    fn test_map_mayan_mctp_smart_contract_call() {
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/mayan_mctp_sui_usdc_to_arbitrum_usdc.json")).unwrap();
        let transaction = map_transaction(digest).unwrap();

        assert_eq!(transaction.hash(), "AqXACRuimqMVf4wiVjR3Ch5PBunhQAJY3ZfAMF3MXUsW");
        assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(transaction.from, "0x1b4cd8b734f2465614678ca0450ce9c4f2ff4835c6a7545522892a1a8fb67991");
        assert_eq!(transaction.to, "0xb5bd3599ec7f4ae86afd84398f6f2d862deecce965e8ace2d8d8c8108d5076df");
    }

    #[test]
    fn test_map_transaction_by_hash() {
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/transfer_sui.json")).unwrap();
        let transaction = map_transaction(digest).unwrap();

        assert_eq!(transaction.hash(), TEST_TRANSACTION_ID);
        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
    }

    #[test]
    fn test_map_batch_transfer() {
        let sender = "0x51f8fb274d484b52a286c43219c1ee6d31566fe14d5b8fe6a99e5b4b341a99c5";
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/transfer_sui_batch.json")).unwrap();
        let transaction = map_transaction(digest).unwrap();
        let transfers = transaction.asset_transfers_metadata().unwrap().asset_transfers;

        let first_recipient = "0x16056493c222b101b9b8f79e4f86106de82d429042516c45ece5b35752f1c1bf";

        assert_eq!((transaction.transaction_type.clone(), transaction.asset_id.clone()), (TransactionType::Transfer, Chain::Sui.as_asset_id()));
        assert_eq!((transaction.from.as_str(), transaction.to.as_str(), transaction.value.clone()), (sender, first_recipient, BigUint::from(44_534_000_000_000u64)));
        assert_eq!(transfers.len(), 12);
        assert!(transfers.iter().all(|transfer| transfer.from == sender && transfer.asset_id == Chain::Sui.as_asset_id()));
        assert_eq!(transfers.iter().map(|transfer| &transfer.value).sum::<BigUint>(), BigUint::from(510_974_000_000_000u64));

        let recipient = transaction.finalize(vec!["0xbd10c9293938aab40d1674eddffdd052ac8ebd687edc86c2070b67a634b06714".to_string()]);
        assert_eq!((recipient.value, recipient.direction), (BigUint::from(87_259_000_000_000u64), primitives::TransactionDirection::Incoming));
    }

    #[test]
    fn test_map_multi_asset_transfer() {
        let sender = "0x05457174b18017337c9c5d02f2b344fb00bc6e2ef76a6307c490185f2483e462";
        let recipient = "0x9b2ff13b9a25542cf8a85ca976eb38f62c33e69e234cb9536e973f5f1294ebcc";
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/transfer_multi_asset.json")).unwrap();
        let transaction = map_transaction(digest).unwrap();

        assert_eq!(
            transaction.asset_transfers_metadata().unwrap().asset_transfers,
            [
                (Chain::Sui.as_asset_id(), 1_125_172_768_356u64),
                (AssetId::from_token(Chain::Sui, "0x356a26eb9e012a68958082340d4c4116e7f55615cf27affcff209cf0ae544f59::wal::WAL"), 4_066_936_971_223),
                (AssetId::from_token(Chain::Sui, "0xe1b45a0e641b9955a20aa0ad1c1f4ad86aad8afb07296d4085e349a50e90bdca::blue::BLUE"), 401_847_417_270),
            ]
            .map(|(asset_id, value)| TransactionAssetTransfer {
                asset_id,
                from: sender.to_string(),
                to: recipient.to_string(),
                value: BigUint::from(value),
            })
        );
    }

    #[test]
    fn test_map_object_coin_transfer() {
        let sender = "0x204034556683bfd223c62edd67fec690b1fdf385ae00cad12aed50b4663614c2";
        let usdc = AssetId::from_token(Chain::Sui, SUI_USDC_TOKEN_ID);
        let single: Digest = serde_json::from_str(include_str!("../../testdata/transfer_object_coin.json")).unwrap();
        let batch: Digest = serde_json::from_str(include_str!("../../testdata/transfer_object_coin_batch.json")).unwrap();

        let transaction = map_transaction(single).unwrap();
        let batch = map_transaction(batch).unwrap();

        assert_eq!(
            (transaction.asset_id, transaction.from.as_str(), transaction.to.as_str(), transaction.value, transaction.metadata),
            (usdc.clone(), sender, "0x14f577c80dbbc27e0f3e2e3bfc8de12dd5e67c1d02ebc356c8a86cf4f6c11063", BigUint::from(10_000_000u64), None)
        );
        assert_eq!(
            batch.asset_transfers_metadata().unwrap().asset_transfers,
            [
                ("0x6c98629dc2657560ed8d619535ebd4af871e360bc96e246dcca7fc95a4d10c37", 3_251_147u64),
                ("0xf8da43ad057d5728c89d919b0b2a8e04afb724d569d3b36f94ce6b32b509ebae", 171_478_597),
            ]
            .map(|(to, value)| TransactionAssetTransfer {
                asset_id: usdc.clone(),
                from: sender.to_string(),
                to: to.to_string(),
                value: BigUint::from(value),
            })
        );
    }

    #[test]
    fn test_map_full_type_tags() {
        let digest: Digest = serde_json::from_str(include_str!("../../testdata/stake_grpc.json")).unwrap();
        let transaction = map_transaction(digest).unwrap();

        assert_eq!(transaction.hash(), "DXKezMGJZaxJRC6a6zCr3JdfquYGxgU1zjV4xrNAaCFB");
        assert_eq!(transaction.transaction_type, TransactionType::StakeDelegate);
        assert_eq!(transaction.value, BigUint::from(2000000000u64));
        assert_eq!(transaction.from, TEST_OWNER_ADDRESS);
        assert_eq!(transaction.to, VALIDATOR_ADDRESS);
        assert_eq!(transaction.fee, BigUint::from(10610996u64));
        assert_eq!(map_asset_id(SUI_COIN_TYPE_FULL), Chain::Sui.as_asset_id());

        let native_transfer = map_transaction(Digest::mock(
            vec![],
            vec![BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_COIN_TYPE_FULL, -101744880), BalanceChange::mock(RECIPIENT_ADDRESS, SUI_COIN_TYPE_FULL, 100000000)],
        ))
        .unwrap();

        assert_eq!(native_transfer.transaction_type, TransactionType::Transfer);
        assert_eq!(native_transfer.asset_id, Chain::Sui.as_asset_id());
        assert_eq!(native_transfer.value, BigUint::from(100000000u64));

        let digest: Digest = serde_json::from_str(include_str!("../../testdata/sponsored_transfer_sui.json")).unwrap();
        let sponsored_transfer = map_transaction(digest).unwrap();

        assert_eq!(sponsored_transfer.transaction_type, TransactionType::Transfer);
        assert_eq!(sponsored_transfer.asset_id, Chain::Sui.as_asset_id());
        assert_eq!(sponsored_transfer.from, SPONSORED_TRANSFER_SENDER_ADDRESS);
        assert_eq!(sponsored_transfer.to, TEST_OWNER_ADDRESS);
        assert_eq!(sponsored_transfer.value, BigUint::from(5996594751u64));

        let token_transfer = map_transaction(Digest::mock(
            vec![],
            vec![
                BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_COIN_TYPE_FULL, -1000),
                BalanceChange::mock(TEST_OWNER_ADDRESS, TOKEN_A, -100),
                BalanceChange::mock(RECIPIENT_ADDRESS, TOKEN_A, 100),
            ],
        ))
        .unwrap();

        assert_eq!(token_transfer.transaction_type, TransactionType::Transfer);
        assert_eq!(token_transfer.asset_id, AssetId::from_token(Chain::Sui, TOKEN_A));
        assert_eq!(token_transfer.value, BigUint::from(100u64));

        let swap = map_transaction(Digest {
            move_call_packages: vec!["0x00000000000000000000000000000000000000000000000000000000000000cc".to_string()],
            ..Digest::mock(
                vec![Event::mock("0x00000000000000000000000000000000000000000000000000000000000000cc::pool::SwapEvent", json!({}))],
                vec![
                    BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_COIN_TYPE_FULL, -1000),
                    BalanceChange::mock(TEST_OWNER_ADDRESS, TOKEN_A, -200),
                    BalanceChange::mock(TEST_OWNER_ADDRESS, TOKEN_B, 150),
                ],
            )
        })
        .unwrap();

        assert_eq!(swap.transaction_type, TransactionType::Swap);
        assert_eq!(swap.contract.as_deref(), Some("0x00000000000000000000000000000000000000000000000000000000000000cc"));
        assert_eq!(swap.asset_id, AssetId::from_token(Chain::Sui, TOKEN_A));
        assert_eq!(swap.value, BigUint::from(200u64));
        let metadata = swap.swap_metadata().unwrap();
        assert_eq!(metadata.from_asset, AssetId::from_token(Chain::Sui, TOKEN_A));
        assert_eq!(metadata.from_value, BigUint::from(200u64));
        assert_eq!(metadata.to_asset, AssetId::from_token(Chain::Sui, TOKEN_B));
        assert_eq!(metadata.to_value, BigUint::from(150u64));

        let unstake = map_transaction(Digest::mock(
            vec![Event::mock(
                full_coin_type(SUI_UNSTAKE_EVENT),
                json!({
                    "principal_amount": "3000000000",
                    "reward_amount": "42",
                    "staker_address": TEST_OWNER_ADDRESS,
                    "validator_address": VALIDATOR_ADDRESS,
                }),
            )],
            vec![BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_COIN_TYPE_FULL, 3000000000)],
        ))
        .unwrap();

        assert_eq!(unstake.transaction_type, TransactionType::StakeUndelegate);
        assert_eq!(unstake.value, BigUint::from(3000000000u64));
        assert_eq!(unstake.from, TEST_OWNER_ADDRESS);
        assert_eq!(unstake.to, VALIDATOR_ADDRESS);
    }

    #[test]
    fn test_map_transaction_rejects_non_integer_stake_amount() {
        let malformed_stake = map_transaction(Digest::mock(
            vec![Event::mock(
                full_coin_type(SUI_STAKE_EVENT),
                json!({
                    "amount": "54.108086",
                    "staker_address": TEST_OWNER_ADDRESS,
                    "validator_address": VALIDATOR_ADDRESS,
                }),
            )],
            vec![BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_COIN_TYPE_FULL, -3000000000)],
        ));
        assert!(malformed_stake.is_none());

        let malformed_unstake = map_transaction(Digest::mock(
            vec![Event::mock(
                full_coin_type(SUI_UNSTAKE_EVENT),
                json!({
                    "principal_amount": "",
                    "reward_amount": "42",
                    "staker_address": TEST_OWNER_ADDRESS,
                    "validator_address": VALIDATOR_ADDRESS,
                }),
            )],
            vec![BalanceChange::mock(TEST_OWNER_ADDRESS, SUI_COIN_TYPE_FULL, 3000000000)],
        ));
        assert!(malformed_unstake.is_none());
    }
}
