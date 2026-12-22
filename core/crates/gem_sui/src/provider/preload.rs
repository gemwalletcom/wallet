use std::error::Error;

#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::{ChainTransactionLoad, TransactionFeeEstimate, TransactionFeeEstimates};
use gem_encoding::decode_base64;
use num_bigint::BigInt;
use primitives::swap::SwapQuoteDataType;
use primitives::{AssetId, Chain, FeeRate, StakeType, TransactionFee, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput, TransferDataExtra};

use crate::{
    SUI_COIN_TYPE,
    constants::{COIN_OBJECT_STORAGE_COST, ESTIMATION_GAS_BUDGET, SWAP_GAS_UNITS, TOKEN_TRANSFER_GAS_UNITS, TRANSFER_GAS_UNITS},
    models::{Coin, GasEstimate, OwnedCoins, SuiObject},
};
use crate::{
    provider::preload_mapper::{map_gas_estimate, map_gas_reservation_context, map_message_bytes, map_prebuilt_estimate, map_prebuilt_transaction, map_transaction_fee, map_transaction_fee_rates, map_transaction_plan},
    rpc::{
        SuiClient, SuiProvider,
        mapper::{map_balance, map_coins, map_dry_run, map_object, map_reference_gas_price},
        proto::FieldMask,
    },
    tx_builder::{
        finish_transaction_json,
        gas::{requires_address_balance_reservation, reserve_address_balance},
        is_transaction_json,
    },
    types::Transaction,
};

#[cfg(feature = "rpc")]
#[async_trait]
impl ChainTransactionLoad for SuiProvider {
    async fn get_transaction_preload(&self, _input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
        Ok(TransactionLoadMetadata::None)
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        let input = self.finish_transaction_json_input(input).await?;
        let sender_address = input.sender_address.clone();
        let signers = async { Ok(self.get_address_signers_or_sender(&sender_address).await) };
        let ((fee, message_bytes), signers) = futures::try_join!(self.load_transaction(input), signers)?;

        Ok(TransactionLoadData {
            fee,
            metadata: TransactionLoadMetadata::Sui { message_bytes, signers },
        })
    }

    async fn get_transaction_fee_rates(&self, _input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        let gas_price = self.get_gas_price().await?;
        Ok(map_transaction_fee_rates(BigInt::from(gas_price)))
    }
}

#[cfg(feature = "rpc")]
pub(crate) fn map_transaction_fee_estimates(rates: Vec<FeeRate>) -> TransactionFeeEstimates {
    let estimate = |units: u64| {
        rates
            .iter()
            .map(|rate| TransactionFeeEstimate {
                priority: rate.priority,
                gas_price_type: rate.gas_price_type.clone(),
                fee: rate.gas_price_type.total_fee() * units + COIN_OBJECT_STORAGE_COST,
            })
            .collect()
    };
    TransactionFeeEstimates {
        fee_asset: AssetId::from_chain(Chain::Sui),
        transfer: estimate(TRANSFER_GAS_UNITS),
        token_transfer: Some(estimate(TOKEN_TRANSFER_GAS_UNITS)),
        swap: Some(estimate(SWAP_GAS_UNITS)),
    }
}

impl SuiClient {
    pub(crate) async fn get_address_signers_or_sender(&self, sender_address: &str) -> Vec<String> {
        self.get_address_signers(sender_address).await.unwrap_or_else(|_| vec![sender_address.to_string()])
    }

    async fn load_transaction(&self, input: TransactionLoadInput) -> Result<(TransactionFee, String), Box<dyn Error + Sync + Send>> {
        let (sui_coins, token_coins, objects) = self.get_coins_for_input_type(input.sender_address.as_str(), &input.input_type).await?;

        let gas_price = input.gas_price.clone();
        let sui_total = sui_coins.total();
        let gas_coin_total = (!sui_coins.coins.is_empty()).then(|| sui_coins.coin_total());

        match map_prebuilt_transaction(&input.input_type)? {
            Some(output) => {
                let estimate = map_prebuilt_estimate(self.estimate_gas(&output.base64_encoded(), gas_coin_total).await?, &input.input_type)?;
                Ok((map_transaction_fee(estimate.fee, estimate.budget, &gas_price), map_message_bytes(&output)))
            }
            None => {
                let plan = map_transaction_plan(input, sui_coins, token_coins, objects)?;
                let gas_room = plan.gas_room(sui_total);
                let estimate = self.estimate_gas_within(gas_room, gas_coin_total, |gas_budget| Ok(plan.build(gas_budget)?.base64_encoded())).await?;
                let gas_budget = estimate.budget_within(gas_room);
                Ok((map_transaction_fee(estimate.fee, gas_budget, &gas_price), map_message_bytes(&plan.build(gas_budget)?)))
            }
        }
    }

    pub async fn get_gas_price(&self) -> Result<u64, Box<dyn Error + Send + Sync>> {
        map_reference_gas_price(self.get_epoch(None, Some(FieldMask::from_path_string("reference_gas_price"))).await?)
    }

    pub async fn get_coins(&self, address: &str, coin_type: &str) -> Result<OwnedCoins<Coin>, Box<dyn Error + Send + Sync>> {
        let (objects, balance) = futures::try_join!(self.list_coin_objects(address, coin_type), self.get_balance(address, coin_type))?;
        Ok(OwnedCoins::new(coin_type.to_string(), map_coins(objects)?, map_balance(balance, coin_type).address_balance))
    }

    pub async fn get_gas_coins(&self, address: &str) -> Result<OwnedCoins<Coin>, Box<dyn Error + Send + Sync>> {
        let coins = self.get_coins(address, SUI_COIN_TYPE).await?;
        if !requires_address_balance_reservation(&coins) {
            return Ok(coins);
        }

        let (service_info, epoch) = futures::try_join!(self.get_service_info(), self.get_epoch(None, Some(FieldMask::from_path_string("epoch"))))?;
        reserve_address_balance(coins, address, map_gas_reservation_context(service_info, epoch)?).map_err(|error| Box::new(error) as Box<dyn Error + Send + Sync>)
    }

    pub async fn estimate_gas(&self, tx_data: &str, gas_coin_total: Option<u64>) -> Result<GasEstimate, Box<dyn Error + Send + Sync>> {
        let transaction: Transaction = bcs::from_bytes(&decode_base64(tx_data)?)?;
        match gas_coin_total {
            Some(total) if total < transaction.gas_payment.budget => self.estimate_gas_without_gas_coins(tx_data).await,
            _ => map_gas_estimate(map_dry_run(self.dry_run(tx_data.to_string()).await?)?),
        }
    }

    pub async fn estimate_gas_within(&self, gas_room: u64, gas_coin_total: Option<u64>, transaction: impl Fn(u64) -> Result<String, Box<dyn Error + Send + Sync>>) -> Result<GasEstimate, Box<dyn Error + Send + Sync>> {
        let estimate_budget = gas_room.min(ESTIMATION_GAS_BUDGET);
        match self.estimate_gas(&transaction(estimate_budget)?, gas_coin_total).await.and_then(GasEstimate::successful) {
            Ok(estimate) => Ok(estimate),
            Err(_) if gas_room < ESTIMATION_GAS_BUDGET => self.estimate_gas_without_gas_coins(&transaction(ESTIMATION_GAS_BUDGET)?).await?.successful(),
            Err(error) => Err(error),
        }
    }

    async fn estimate_gas_without_gas_coins(&self, tx_data: &str) -> Result<GasEstimate, Box<dyn Error + Send + Sync>> {
        map_gas_estimate(map_dry_run(self.dry_run_without_gas_coins(tx_data).await?)?)
    }

    async fn finish_transaction_json_input(&self, input: TransactionLoadInput) -> Result<TransactionLoadInput, Box<dyn Error + Send + Sync>> {
        let TransactionLoadInput {
            sender_address,
            sender_public_key,
            destination_address,
            value,
            input_type,
            gas_price,
            memo,
            is_max_value,
            metadata,
        } = input;

        let input_type = match input_type {
            TransactionInputType::Generic { asset, metadata: app_metadata, extra } if extra.data.as_deref().is_some_and(is_transaction_json) => TransactionInputType::Generic {
                asset,
                metadata: app_metadata,
                extra: self.finish_transaction_json_extra(&sender_address, extra).await?,
            },
            TransactionInputType::Payment { asset, invoice, extra } if extra.data.as_deref().is_some_and(is_transaction_json) => TransactionInputType::Payment {
                asset,
                invoice,
                extra: self.finish_transaction_json_extra(&sender_address, extra).await?,
            },
            other => other,
        };

        Ok(TransactionLoadInput {
            sender_address,
            sender_public_key,
            destination_address,
            value,
            input_type,
            gas_price,
            memo,
            is_max_value,
            metadata,
        })
    }

    async fn finish_transaction_json_extra(&self, sender_address: &str, extra: TransferDataExtra) -> Result<TransferDataExtra, Box<dyn Error + Send + Sync>> {
        let transaction_json = String::from_utf8(extra.data.clone().unwrap_or_default()).map_err(|_| "Invalid UTF-8 data for Sui generic input")?;
        let output = finish_transaction_json(self, &transaction_json, sender_address).await?;
        Ok(TransferDataExtra {
            data: Some(output.base64_encoded().into_bytes()),
            ..extra
        })
    }

    async fn get_coins_for_input_type(&self, address: &str, input_type: &TransactionInputType) -> Result<(OwnedCoins<Coin>, Option<OwnedCoins<Coin>>, Vec<SuiObject>), Box<dyn Error + Send + Sync>> {
        match input_type {
            TransactionInputType::Transfer { asset } | TransactionInputType::Withdrawal { asset } => self.get_transfer_coins(address, asset.id.token_id.as_deref()).await,
            TransactionInputType::Stake { stake_type, .. } => match stake_type {
                StakeType::Stake(_) => Ok((self.get_gas_coins(address).await?, None, Vec::new())),
                StakeType::Unstake(delegation) => {
                    let (gas_coins, staked_object) = futures::try_join!(self.get_gas_coins(address), self.get_object(delegation.base.delegation_id.clone()))?;
                    Ok((gas_coins, None, vec![map_object(staked_object)?]))
                }
                StakeType::Redelegate(_) | StakeType::Rewards(_) | StakeType::Withdraw(_) | StakeType::Freeze(_) | StakeType::Unfreeze(_) => Err("Unsupported stake type for Sui".into()),
            },
            TransactionInputType::Swap { from_asset, swap_data, .. } => match swap_data.data.data_type {
                SwapQuoteDataType::Transfer => self.get_transfer_coins(address, from_asset.id.token_id.as_deref()).await,
                SwapQuoteDataType::Contract => Ok((OwnedCoins::default(), None, Vec::new())),
            },
            TransactionInputType::Generic { .. } | TransactionInputType::Payment { .. } => Ok((OwnedCoins::default(), None, Vec::new())),
            TransactionInputType::Deposit { .. }
            | TransactionInputType::TokenApprove { .. }
            | TransactionInputType::TransferNft { .. }
            | TransactionInputType::Account { .. }
            | TransactionInputType::Perpetual { .. }
            | TransactionInputType::Earn { .. } => Err("Unsupported transaction type for Sui".into()),
        }
    }

    async fn get_transfer_coins(&self, address: &str, token_id: Option<&str>) -> Result<(OwnedCoins<Coin>, Option<OwnedCoins<Coin>>, Vec<SuiObject>), Box<dyn Error + Send + Sync>> {
        match token_id {
            None => Ok((self.get_gas_coins(address).await?, None, Vec::new())),
            Some(token_id) => {
                let (gas_coins, token_coins) = futures::try_join!(self.get_gas_coins(address), self.get_coins(address, token_id))?;
                Ok((gas_coins, Some(token_coins), Vec::new()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gem_jsonrpc::grpc::GrpcTransport;

    use super::*;
    use crate::provider::testkit::TEST_ADDRESS;

    #[derive(Debug)]
    struct OfflineTransport;

    #[async_trait]
    impl GrpcTransport for OfflineTransport {
        async fn unary(&self, _endpoint: &str, _path: &str, _body: Vec<u8>) -> Result<Vec<u8>, Box<dyn Error + Send + Sync>> {
            Err("offline".into())
        }
    }

    #[tokio::test]
    async fn test_failed_signer_lookup_falls_back_to_the_sender() {
        let client = SuiClient::new_with_transport("https://example.com", Arc::new(OfflineTransport));

        assert_eq!(client.get_address_signers(TEST_ADDRESS).await.unwrap_err().to_string(), "offline");
        assert_eq!(client.get_address_signers_or_sender(TEST_ADDRESS).await, vec![TEST_ADDRESS.to_string()]);
    }

    #[test]
    fn test_map_transaction_fee_estimates_adds_coin_storage() {
        let estimates = map_transaction_fee_estimates(map_transaction_fee_rates(BigInt::from(100)));
        let fee = |estimates: &[TransactionFeeEstimate], priority| estimates.iter().find(|estimate| estimate.priority == priority).unwrap().fee.clone();

        assert_eq!(fee(&estimates.transfer, primitives::FeePriority::Normal), BigInt::from(1_098_000));
        assert_eq!(fee(&estimates.transfer, primitives::FeePriority::Fast), BigInt::from(1_188_000));
        assert_eq!(fee(estimates.token_transfer.as_deref().unwrap(), primitives::FeePriority::Normal), BigInt::from(1_098_000));
        assert_eq!(fee(estimates.swap.as_deref().unwrap(), primitives::FeePriority::Normal), BigInt::from(2_088_000));
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::encode_transfer;
    use crate::models::{Gas, TransferInput};
    use crate::provider::testkit::*;
    use chain_traits::ChainStaking;
    use chain_traits::ChainTransactionLoad;
    use gem_encoding::decode_base64;
    use num_bigint::BigUint;
    use primitives::hex;
    use primitives::swap::SwapData;
    use primitives::{Asset, Chain, Delegation, DelegationState, FeePriority, StakeType, SwapProvider, TransactionLoadInput};

    #[tokio::test]
    async fn test_sui_get_address_signers() {
        let client = create_sui_test_client();

        assert_eq!(client.get_address_signers(TEST_ADDRESS).await.unwrap(), vec![TEST_ADDRESS.to_string()]);
        assert_eq!(client.get_address_signers(TEST_ADDRESS_EMPTY).await.unwrap(), vec![TEST_ADDRESS_EMPTY.to_string()]);
        assert_eq!(
            client.get_address_signers(TEST_ADDRESS_WITH_ALIASES).await.unwrap(),
            vec![
                "0x66b816ed783020ecafb802627afc13d552d7f1235d5ae415ce659a449e15bf05".to_string(),
                "0x33a86fba8fc9aae2067ffc4705108fbf45d76ecacff342eafb32b26030756fb5".to_string()
            ]
        );
    }

    #[tokio::test]
    async fn test_sui_get_transaction_fee_rates() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let rates = client.get_transaction_fee_rates(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Sui) }).await?;

        println!("Sui transaction fee rates: {:?}", rates);

        assert_eq!(rates.len(), 2);
        assert_eq!(rates[0].priority, FeePriority::Normal);
        assert_eq!(rates[1].priority, FeePriority::Fast);

        Ok(())
    }

    #[tokio::test]
    async fn test_sui_dry_run_without_gas_coins_ignores_their_balance() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let coins = client.get_gas_coins(TEST_ADDRESS).await?;
        let gas = Gas {
            budget: coins.coin_total() + 1,
            price: client.get_gas_price().await?,
        };
        let transaction = encode_transfer(&TransferInput {
            sender: TEST_ADDRESS.to_string(),
            recipient: TEST_ADDRESS.to_string(),
            amount: 1_000,
            coins,
            send_max: false,
            gas,
        })?
        .base64_encoded();

        assert!(client.dry_run(transaction.clone()).await.and_then(map_dry_run).is_err());
        assert_eq!(map_dry_run(client.dry_run_without_gas_coins(&transaction).await?)?.effects.status.status, "success");

        Ok(())
    }

    #[tokio::test]
    async fn test_sui_contract_swap_with_stale_gas_coin_fails_to_load() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let transaction = encode_transfer(&TransferInput {
            sender: TEST_ADDRESS.to_string(),
            recipient: TEST_ADDRESS.to_string(),
            amount: 1_000,
            coins: OwnedCoins::mock_sui(),
            send_max: false,
            gas: Gas {
                budget: 5_000_000,
                price: client.get_gas_price().await?,
            },
        })?
        .base64_encoded();
        let input = TransactionLoadInput {
            sender_address: TEST_ADDRESS.to_string(),
            input_type: TransactionInputType::Swap {
                from_asset: Asset::from_chain(Chain::Sui),
                to_asset: Asset::from_chain(Chain::Sui),
                swap_data: SwapData::mock_with_provider_data(SwapProvider::CetusClmm, &transaction, None),
            },
            ..TransactionLoadInput::mock()
        };

        assert!(client.get_transaction_load(input).await.is_err());

        Ok(())
    }

    #[tokio::test]
    async fn test_sui_get_transaction_preload() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let input = TransactionPreloadInput {
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Sui) },
            references: vec![],
        };

        let _metadata = client.get_transaction_preload(input).await?;

        Ok(())
    }

    #[tokio::test]
    async fn test_sui_get_transaction_preload_unstake() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();

        let user_address = TEST_ADDRESS;
        let delegation_id = client
            .get_staking_delegations(user_address.to_string())
            .await?
            .into_iter()
            .find(|delegation| delegation.state == DelegationState::Active)
            .ok_or("No active Sui stake found for test address")?
            .delegation_id;

        let delegation = Delegation::mock_with_id(delegation_id);
        let stake_type = StakeType::Unstake(delegation);

        let input = TransactionLoadInput {
            sender_address: user_address.to_string(),
            sender_public_key: None,
            destination_address: user_address.to_string(),
            value: BigUint::from(1000000000u64),
            input_type: TransactionInputType::Stake {
                asset: Asset::from_chain(Chain::Sui),
                stake_type,
            },
            gas_price: primitives::GasPriceType::regular(BigInt::from(1000)),
            memo: None,
            is_max_value: false,
            metadata: TransactionLoadMetadata::None,
        };

        let result = client.get_transaction_load(input).await?;

        match result.metadata {
            TransactionLoadMetadata::Sui { message_bytes, .. } => {
                assert!(!message_bytes.is_empty());
                println!("Sui unstake transaction data: {} chars", message_bytes.len());

                assert!(message_bytes.contains('_'));
                let parts: Vec<&str> = message_bytes.split('_').collect();
                assert_eq!(parts.len(), 2);

                assert!(decode_base64(parts[0]).is_ok());
                assert!(hex::decode(parts[1]).is_ok());
            }
            _ => panic!("Expected Sui metadata for unstake transaction"),
        }

        assert!(result.fee.fee > BigInt::from(0));
        assert!(result.fee.gas_limit > BigInt::from(0));
        assert!(result.fee.gas_limit >= result.fee.fee);

        println!("Unstake transaction fee: {}", result.fee.fee);

        Ok(())
    }
}
