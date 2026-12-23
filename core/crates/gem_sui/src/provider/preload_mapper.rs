use primitives::hex;
use std::{collections::HashMap, error::Error};

use num_bigint::BigInt;
use num_traits::ToPrimitive;
use primitives::swap::SwapQuoteDataType;
use primitives::{AssetId, Chain, FeePriority, FeeRate, GasPriceType, StakeType, TransactionFee, TransactionInputType, TransactionLoadInput};

use crate::{
    constants::{COIN_OBJECT_STORAGE_COST, TRANSFER_GAS_UNITS},
    encode_split_and_stake, encode_token_transfer, encode_transfer, encode_unstake,
    gas_budget::GAS_BUDGET_MULTIPLIER,
    models::{Coin, Gas, GasEstimate, Object, OwnedCoins, StakeInput, SuiObject, SuiTransaction, TokenTransferInput, TransferInput, TxOutput, UnstakeInput},
    rpc::{
        mapper::map_epoch,
        proto::{GetEpochResponse, GetServiceInfoResponse},
    },
    tx_builder::gas::GasReservationContext,
    types::Digest,
    validate_and_hash,
};

pub fn map_transaction_fee_rates(base_gas_price: BigInt) -> Vec<FeeRate> {
    vec![
        FeeRate::new(FeePriority::Normal, GasPriceType::regular(&base_gas_price * BigInt::from(110) / BigInt::from(100))),
        FeeRate::new(FeePriority::Fast, GasPriceType::regular(&base_gas_price * BigInt::from(2))),
    ]
}

pub(crate) fn map_gas_estimate(simulation: SuiTransaction) -> Result<GasEstimate, Box<dyn Error + Send + Sync>> {
    let fee = simulation.effects.gas_used.calculate_gas_budget()?;
    Ok(GasEstimate {
        fee,
        budget: fee * GAS_BUDGET_MULTIPLIER / 100,
        status: simulation.effects.status,
    })
}

pub(crate) fn map_gas_reservation_context(service_info: GetServiceInfoResponse, epoch: GetEpochResponse) -> Result<GasReservationContext, Box<dyn Error + Send + Sync>> {
    let epoch = map_epoch(epoch)?.epoch;
    let chain_id = service_info.chain_id.ok_or("missing Sui chain id")?.parse::<Digest>()?;
    Ok(GasReservationContext { epoch, chain_id })
}

pub(crate) fn map_message_bytes(output: &TxOutput) -> String {
    format!("{}_{}", output.base64_encoded(), hex::encode(&output.hash))
}

pub(crate) fn map_transaction_fee(fee: u64, gas_budget: u64, gas_price: &GasPriceType) -> TransactionFee {
    TransactionFee {
        fee: BigInt::from(fee),
        gas_price_type: gas_price.clone(),
        gas_limit: BigInt::from(gas_budget),
        options: HashMap::new(),
        fee_asset: AssetId::from_chain(Chain::Sui),
    }
}

pub(crate) fn map_prebuilt_transaction(input_type: &TransactionInputType) -> Result<Option<TxOutput>, Box<dyn Error + Send + Sync>> {
    match input_type {
        TransactionInputType::Swap { swap_data, .. } => match swap_data.data.data_type {
            SwapQuoteDataType::Contract => Ok(Some(validate_and_hash(&swap_data.data.data)?)),
            SwapQuoteDataType::Transfer => Ok(None),
        },
        TransactionInputType::Generic { extra, .. } | TransactionInputType::Payment { extra, .. } => {
            let raw_data = extra.data.as_deref().ok_or("Missing transaction data for Sui generic input")?;
            let encoded = std::str::from_utf8(raw_data).map_err(|_| "Invalid UTF-8 data for Sui generic input")?;
            Ok(Some(validate_and_hash(encoded)?))
        }
        TransactionInputType::Transfer { .. }
        | TransactionInputType::Withdrawal { .. }
        | TransactionInputType::Deposit { .. }
        | TransactionInputType::Stake { .. }
        | TransactionInputType::TokenApprove { .. }
        | TransactionInputType::TransferNft { .. }
        | TransactionInputType::Account { .. }
        | TransactionInputType::Perpetual { .. }
        | TransactionInputType::Earn { .. } => Ok(None),
    }
}

pub(crate) fn map_prebuilt_estimate(estimate: GasEstimate, input_type: &TransactionInputType) -> Result<GasEstimate, Box<dyn Error + Send + Sync>> {
    match input_type {
        TransactionInputType::Generic { .. } | TransactionInputType::Payment { .. } => Ok(estimate),
        _ => estimate.successful(),
    }
}

pub(crate) enum SuiTransactionPlan {
    Transfer(TransferInput),
    TokenTransfer(TokenTransferInput),
    Stake(StakeInput),
    Unstake(UnstakeInput),
}

impl SuiTransactionPlan {
    pub(crate) fn gas_room(&self, sui_total: u64) -> u64 {
        let spent = match self {
            Self::Transfer(input) if input.send_max => 0,
            Self::Transfer(input) => input.amount,
            Self::Stake(input) => input.stake_amount,
            Self::TokenTransfer(_) | Self::Unstake(_) => 0,
        };
        sui_total.saturating_sub(spent)
    }

    pub(crate) fn build(&self, gas_budget: u64) -> Result<TxOutput, Box<dyn Error + Send + Sync>> {
        let gas = |gas: &Gas| Gas { budget: gas_budget, price: gas.price };
        match self {
            Self::Transfer(input) => encode_transfer(&TransferInput { gas: gas(&input.gas), ..input.clone() }),
            Self::TokenTransfer(input) => encode_token_transfer(&TokenTransferInput { gas: gas(&input.gas), ..input.clone() }),
            Self::Stake(input) => encode_split_and_stake(&StakeInput { gas: gas(&input.gas), ..input.clone() }),
            Self::Unstake(input) => encode_unstake(&UnstakeInput { gas: gas(&input.gas), ..input.clone() }),
        }
    }
}

pub(crate) fn map_transaction_plan(input: TransactionLoadInput, sui_coins: OwnedCoins<Coin>, token_coins: Option<OwnedCoins<Coin>>, objects: Vec<SuiObject>) -> Result<SuiTransactionPlan, Box<dyn Error + Send + Sync>> {
    let TransactionLoadInput {
        sender_address: sender,
        destination_address,
        value,
        input_type,
        gas_price,
        is_max_value,
        ..
    } = input;
    let gas = Gas {
        budget: 0,
        price: gas_price.gas_price_u64()?,
    };
    let amount = || value.to_u64().ok_or("Sui amount is too large");

    match input_type {
        TransactionInputType::Transfer { asset } | TransactionInputType::Withdrawal { asset } | TransactionInputType::Deposit { asset } => map_asset_transfer(
            TransferInput {
                sender,
                recipient: destination_address,
                amount: amount()?,
                send_max: is_max_value,
                coins: sui_coins,
                gas,
            },
            asset.id.token_id.is_some(),
            token_coins,
        ),
        TransactionInputType::Stake { stake_type, .. } => match stake_type {
            StakeType::Stake(validator) => Ok(SuiTransactionPlan::Stake(StakeInput {
                sender,
                validator: validator.id,
                stake_amount: amount()?,
                gas,
                coins: sui_coins,
            })),
            StakeType::Unstake(delegation) => {
                let gas_coin = sui_coins.coins.first().ok_or("No gas coins available for unstake")?.clone();
                let staked_object = objects.iter().find(|obj| obj.object_id == delegation.base.delegation_id).ok_or("Staked SUI object not found in provided objects")?;

                let staked_sui = Object {
                    object_id: staked_object.object_id.parse().map_err(|error| format!("invalid staked Sui object id: {error}"))?,
                    version: staked_object.version.parse().map_err(|error| format!("invalid staked Sui object version: {error}"))?,
                    digest: staked_object.digest.parse().map_err(|error| format!("invalid staked Sui object digest: {error}"))?,
                };

                Ok(SuiTransactionPlan::Unstake(UnstakeInput { sender, staked_sui, gas, gas_coin }))
            }
            StakeType::Redelegate(_) | StakeType::Rewards(_) | StakeType::Withdraw(_) | StakeType::Freeze(_) | StakeType::Unfreeze(_) => Err("Unsupported stake type for Sui".into()),
        },
        TransactionInputType::Swap { from_asset, swap_data, .. } => match swap_data.data.data_type {
            SwapQuoteDataType::Transfer => map_asset_transfer(
                TransferInput {
                    sender,
                    recipient: swap_data.data.to,
                    amount: amount()?,
                    send_max: is_max_value && !leaves_gas_to_split(sui_coins.total().saturating_sub(amount()?), gas.price),
                    coins: sui_coins,
                    gas,
                },
                from_asset.id.token_id.is_some(),
                token_coins,
            ),
            SwapQuoteDataType::Contract => Err("Sui contract swap is prebuilt".into()),
        },
        TransactionInputType::Generic { .. } | TransactionInputType::Payment { .. } => Err("Sui dapp request is prebuilt".into()),
        TransactionInputType::TokenApprove { .. } | TransactionInputType::TransferNft { .. } | TransactionInputType::Account { .. } | TransactionInputType::Perpetual { .. } | TransactionInputType::Earn { .. } => {
            Err("Unsupported transaction type for Sui".into())
        }
    }
}

fn leaves_gas_to_split(gas_room: u64, gas_price: u64) -> bool {
    gas_room >= gas_price * TRANSFER_GAS_UNITS + 2 * COIN_OBJECT_STORAGE_COST
}

fn map_asset_transfer(input: TransferInput, is_token: bool, token_coins: Option<OwnedCoins<Coin>>) -> Result<SuiTransactionPlan, Box<dyn Error + Send + Sync>> {
    if !is_token {
        return Ok(SuiTransactionPlan::Transfer(input));
    }
    let tokens = token_coins.ok_or("Missing token coins set for Sui token transfer")?;
    Ok(SuiTransactionPlan::TokenTransfer(TokenTransferInput {
        sender: input.sender,
        recipient: input.recipient,
        amount: input.amount,
        tokens,
        gas: input.gas,
        gas_coins: input.coins.coins,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{GasUsed, SuiEffects, SuiStatus};
    use crate::provider::testkit::TEST_ADDRESS_EMPTY;
    use num_bigint::BigUint;
    use primitives::{
        Asset, AssetType, Chain, Delegation, StakeType, SwapProvider, TransactionInputType, TransactionLoadInput,
        asset_constants::SUI_USDC_ASSET_ID,
        swap::{SwapData, SwapQuoteData},
    };

    fn map_transaction_data(input: TransactionLoadInput, sui_coins: OwnedCoins<Coin>, token_coins: Option<OwnedCoins<Coin>>, objects: Vec<SuiObject>, gas_budget: u64) -> Result<String, Box<dyn Error + Send + Sync>> {
        let output = match map_prebuilt_transaction(&input.input_type)? {
            Some(output) => output,
            None => map_transaction_plan(input, sui_coins, token_coins, objects)?.build(gas_budget)?,
        };
        Ok(map_message_bytes(&output))
    }

    #[test]
    fn test_map_gas_estimate() {
        let status = SuiStatus { status: "success".to_string(), error: None };
        let simulation = SuiTransaction {
            effects: SuiEffects {
                gas_used: GasUsed {
                    computation_cost: BigUint::from(611_000u64),
                    storage_cost: BigUint::from(2_424_400u64),
                    storage_rebate: BigUint::from(2_400_156u64),
                    non_refundable_storage_fee: BigUint::from(0u64),
                },
                status: status.clone(),
            },
        };

        assert_eq!(map_gas_estimate(simulation).unwrap(), GasEstimate { fee: 635_244, budget: 762_292, status });
    }

    #[test]
    fn test_prebuilt_estimate_fails_only_for_swaps() {
        let failed = || GasEstimate {
            fee: 100_000,
            budget: 120_000,
            status: SuiStatus {
                status: "failure".to_string(),
                error: Some("InsufficientCoinBalance".to_string()),
            },
        };
        let sui = Asset::from_chain(Chain::Sui);
        let dapp_request = TransactionInputType::Generic {
            asset: sui.clone(),
            metadata: primitives::ApplicationMetadata::mock(),
            extra: primitives::TransferDataExtra::mock(),
        };
        let contract_swap = TransactionInputType::Swap {
            from_asset: sui.clone(),
            to_asset: sui,
            swap_data: SwapData::mock_with_provider_data(SwapProvider::CetusClmm, "", None),
        };

        assert_eq!(map_prebuilt_estimate(failed(), &dapp_request).unwrap(), failed());
        assert!(map_prebuilt_estimate(failed(), &contract_swap).is_err());
    }

    #[test]
    fn test_gas_room_is_what_the_transaction_leaves_for_gas() {
        let coins = OwnedCoins::new(crate::SUI_COIN_TYPE.to_string(), vec![Coin::mock_sui()], 1_000_000_000);
        let sui = Asset::from_chain(Chain::Sui);
        let usdc = Asset::new(SUI_USDC_ASSET_ID.clone(), "USDC".into(), "USDC".into(), 6, AssetType::TOKEN);
        let token_coins = OwnedCoins::new(usdc.id.token_id.clone().unwrap(), vec![], 20_000_000);
        let deposit = |from_asset: Asset| TransactionInputType::Swap {
            from_asset,
            to_asset: Asset::from_chain(Chain::Ton),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "2000000000", "1", TEST_ADDRESS_EMPTY),
        };
        let room_for = |input_type: TransactionInputType, value: u64, is_max_value: bool| {
            let input = TransactionLoadInput {
                input_type,
                value: BigUint::from(value),
                is_max_value,
                ..TransactionLoadInput::mock()
            };
            map_transaction_plan(input, coins.clone(), Some(token_coins.clone()), vec![]).unwrap().gas_room(coins.total())
        };
        let room = |input_type: TransactionInputType, is_max_value: bool| room_for(input_type, 5_999_000_000, is_max_value);

        assert_eq!(room(TransactionInputType::Transfer { asset: sui.clone() }, false), 1_000_000);
        assert_eq!(room(TransactionInputType::Transfer { asset: sui.clone() }, true), 6_000_000_000);
        assert_eq!(room(TransactionInputType::Transfer { asset: usdc.clone() }, false), 6_000_000_000);
        assert_eq!(room(deposit(sui.clone()), false), 1_000_000);
        assert_eq!(room(deposit(sui.clone()), true), 6_000_000_000, "a Max deposit lowered by its own fee still sends the whole coin");
        assert_eq!(room_for(deposit(sui.clone()), 5_950_000_000, true), 50_000_000, "an exact amount keeps its reserve");
        assert_eq!(room_for(deposit(sui.clone()), 6_000_000_000, true), 6_000_000_000);
        assert_eq!(room(deposit(usdc), false), 6_000_000_000);
        assert_eq!(
            room(
                TransactionInputType::Stake {
                    asset: sui.clone(),
                    stake_type: StakeType::Stake(primitives::DelegationValidator::mock()),
                },
                true
            ),
            1_000_000
        );
        let message = map_transaction_data(TransactionLoadInput::mock(), OwnedCoins::mock_sui(), None, vec![], 25_000_000).unwrap();
        let (payload, _) = message.split_once('_').unwrap();
        let contract_swap = TransactionInputType::Swap {
            from_asset: sui.clone(),
            to_asset: sui.clone(),
            swap_data: SwapData::mock_with_provider_data(SwapProvider::CetusClmm, payload, None),
        };
        let dapp_request = TransactionInputType::Generic {
            asset: sui.clone(),
            metadata: primitives::ApplicationMetadata::mock(),
            extra: primitives::TransferDataExtra {
                data: Some(payload.as_bytes().to_vec()),
                ..primitives::TransferDataExtra::mock()
            },
        };
        assert!(map_prebuilt_transaction(&contract_swap).unwrap().is_some());
        assert!(map_prebuilt_transaction(&dapp_request).unwrap().is_some());
        assert!(map_prebuilt_transaction(&deposit(sui.clone())).unwrap().is_none());
        assert!(map_prebuilt_transaction(&TransactionInputType::Transfer { asset: sui }).unwrap().is_none());
    }

    #[test]
    fn test_swap_transfer_uses_confirmed_amount_and_deposit_recipient() {
        let input = TransactionLoadInput {
            input_type: TransactionInputType::Swap {
                from_asset: Asset::from_chain(Chain::Sui),
                to_asset: Asset::from_chain(Chain::Ton),
                swap_data: SwapData {
                    data: SwapQuoteData::new_transfer(TEST_ADDRESS_EMPTY.to_string(), BigUint::from(5_000_000_000_u64), None),
                    ..SwapData::mock_transfer(SwapProvider::SwapsXyz, "2000000000", "1", TEST_ADDRESS_EMPTY)
                },
            },
            value: BigUint::from(2_000_000_000_u64),
            is_max_value: true,
            ..TransactionLoadInput::mock()
        };
        let normal_transfer = TransactionLoadInput {
            destination_address: TEST_ADDRESS_EMPTY.to_string(),
            value: BigUint::from(2_000_000_000_u64),
            ..TransactionLoadInput::mock()
        };
        let whole_balance = |input: TransactionLoadInput| TransactionLoadInput {
            value: BigUint::from(5_000_000_000_u64),
            ..input
        };
        let max_transfer = TransactionLoadInput {
            is_max_value: true,
            ..normal_transfer.clone()
        };
        assert_eq!(
            map_transaction_data(input.clone(), OwnedCoins::mock_sui(), None, vec![], 1_000_000).unwrap(),
            map_transaction_data(normal_transfer, OwnedCoins::mock_sui(), None, vec![], 1_000_000).unwrap()
        );
        assert_eq!(
            map_transaction_data(whole_balance(input), OwnedCoins::mock_sui(), None, vec![], 1_000_000).unwrap(),
            map_transaction_data(whole_balance(max_transfer), OwnedCoins::mock_sui(), None, vec![], 1_000_000).unwrap()
        );
    }

    #[test]
    fn test_token_swap_transfer_uses_confirmed_amount_and_deposit_recipient() {
        let asset = Asset::new(SUI_USDC_ASSET_ID.clone(), "USDC".into(), "USDC".into(), 6, AssetType::TOKEN);
        let input = TransactionLoadInput {
            input_type: TransactionInputType::Swap {
                from_asset: asset.clone(),
                to_asset: Asset::from_chain(Chain::Ton),
                swap_data: SwapData {
                    data: SwapQuoteData::new_transfer(TEST_ADDRESS_EMPTY.to_string(), BigUint::from(15_000_000_u64), None),
                    ..SwapData::mock_transfer(SwapProvider::NearIntents, "10000000", "1", TEST_ADDRESS_EMPTY)
                },
            },
            value: BigUint::from(10_000_000_u64),
            is_max_value: true,
            ..TransactionLoadInput::mock()
        };
        let normal_transfer = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: asset.clone() },
            destination_address: TEST_ADDRESS_EMPTY.to_string(),
            value: BigUint::from(10_000_000_u64),
            ..TransactionLoadInput::mock()
        };
        let token_coins = OwnedCoins::new(asset.id.token_id.unwrap(), vec![], 20_000_000);
        assert_eq!(
            map_transaction_data(input, OwnedCoins::mock_sui(), Some(token_coins.clone()), vec![], 1_000_000).unwrap(),
            map_transaction_data(normal_transfer, OwnedCoins::mock_sui(), Some(token_coins), vec![], 1_000_000).unwrap()
        );
    }

    #[test]
    fn test_contract_swap_preserves_payload() {
        let message = map_transaction_data(TransactionLoadInput::mock(), OwnedCoins::mock_sui(), None, vec![], 25_000_000).unwrap();
        let (payload, _) = message.split_once('_').unwrap();
        let input = TransactionLoadInput::mock_with_input_type(TransactionInputType::Swap {
            from_asset: Asset::from_chain(Chain::Sui),
            to_asset: Asset::from_chain(Chain::Sui),
            swap_data: SwapData::mock_with_provider_data(SwapProvider::CetusClmm, payload, None),
        });
        assert_eq!(map_transaction_data(input, OwnedCoins::default(), None, vec![], 1_000_000).unwrap(), message);

        let input = TransactionLoadInput::mock_with_input_type(TransactionInputType::Swap {
            from_asset: Asset::from_chain(Chain::Sui),
            to_asset: Asset::from_chain(Chain::Sui),
            swap_data: SwapData::mock_with_provider_data(SwapProvider::CetusClmm, "invalid transaction", None),
        });
        assert!(map_transaction_data(input, OwnedCoins::mock_sui(), None, vec![], 1_000_000).is_err());
    }

    #[test]
    fn test_unstake_uses_object_reference() {
        let delegation_id = "0x1234567890abcdef1234567890abcdef12345678";
        let delegation = Delegation::mock_with_id(delegation_id.to_string());
        let input_type = TransactionInputType::Stake {
            asset: Asset::from_chain(Chain::Sui),
            stake_type: StakeType::Unstake(delegation),
        };
        let input = TransactionLoadInput::mock_with_input_type(input_type);

        let gas_coins = OwnedCoins::<Coin>::mock_sui();

        let objects = vec![SuiObject {
            object_id: delegation_id.to_string(),
            version: "12345".to_string(),
            digest: "CU86BjXRF1XHFRjKBasCYEuaQxhHuyGBpuoJyqsrYoX5".to_string(),
        }];

        assert!(map_transaction_data(input.clone(), gas_coins.clone(), None, objects.clone(), 25_000_000).is_ok());
        let invalid_objects = vec![SuiObject {
            version: "invalid".to_string(),
            ..objects[0].clone()
        }];
        assert!(map_transaction_data(input, gas_coins, None, invalid_objects, 25_000_000).is_err());
    }

    #[test]
    fn test_map_transaction_fee_rates() {
        let rates = map_transaction_fee_rates(BigInt::from(497));

        assert_eq!(rates.len(), 2);
        assert_eq!(rates[0].priority, FeePriority::Normal);
        assert_eq!(rates[0].gas_price_type.gas_price(), BigInt::from(546));
        assert_eq!(rates[1].priority, FeePriority::Fast);
        assert_eq!(rates[1].gas_price_type.gas_price(), BigInt::from(994));
    }
}
