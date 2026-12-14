use async_trait::async_trait;
use chain_traits::{ChainTransactionLoad, TransactionFeeOperation};
use std::error::Error;

use gem_client::Client;
use primitives::{AssetId, Chain, FeePriority, FeeRate, GasPriceType, TransactionFee, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};

use super::preload_mapper::{map_account_creation_fee, map_gas_limit, map_simulated_transaction, map_transaction_preload};
use crate::models::TransactionPayload;
use crate::provider::payload_builder::{build_delegation_pool_payload_data, build_swap_transaction_payload};
use crate::rpc::client::AptosClient;
use crate::signer::{build_delegation_pool_transaction_payload, build_token_transfer_transaction_payload, build_transfer_transaction_payload};
use crate::{DEFAULT_MAX_GAS_AMOUNT, DEFAULT_SWAP_MAX_GAS_AMOUNT, GAS_LIMIT_MULTIPLIER};

#[async_trait]
impl<C: Client> ChainTransactionLoad for AptosClient<C> {
    fn transaction_fee_estimate_units(&self, operation: TransactionFeeOperation) -> Option<u64> {
        Some(match operation {
            TransactionFeeOperation::Transfer => crate::TRANSFER_GAS_UNITS,
            TransactionFeeOperation::TokenTransfer => crate::TOKEN_TRANSFER_GAS_UNITS,
            TransactionFeeOperation::Swap => crate::SWAP_GAS_UNITS,
        })
    }

    async fn get_transaction_preload(&self, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
        let account = self.get_account(&input.sender_address).await?;
        map_transaction_preload(&account)
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        let sequence = input.metadata.get_sequence()?;
        let gas_price = input.gas_price.gas_price_u64()?;
        let (gas_limit, account_creation_fee) = futures::try_join!(self.calculate_gas_limit(&input), self.get_account_creation_fee(&input.sender_address, sequence))?;
        let gas_limit = map_gas_limit(gas_limit, gas_price, account_creation_fee);
        let fee = TransactionFee::calculate(gas_limit, &input.gas_price, AssetId::from_chain(Chain::Aptos));

        let data = match &input.input_type {
            TransactionInputType::Stake { stake_type, .. } => build_delegation_pool_payload_data(stake_type, &input.value.to_string())?,
            _ => None,
        };

        let metadata = TransactionLoadMetadata::Aptos { sequence, data };

        Ok(TransactionLoadData { fee, metadata })
    }

    async fn get_transaction_fee_rates(&self, _input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        let gas_fee = self.get_gas_price().await?;

        Ok(vec![
            FeeRate::new(FeePriority::Normal, GasPriceType::regular(gas_fee.gas_estimate)),
            FeeRate::new(FeePriority::Fast, GasPriceType::regular(gas_fee.prioritized_gas_estimate)),
        ])
    }
}

impl<C: Client> AptosClient<C> {
    async fn calculate_gas_limit(&self, input: &TransactionLoadInput) -> Result<u64, Box<dyn Error + Send + Sync>> {
        let sequence = input.metadata.get_sequence()?;

        match &input.input_type {
            TransactionInputType::Transfer { asset } | TransactionInputType::Withdrawal { asset } | TransactionInputType::Deposit { asset } | TransactionInputType::TransferNft { asset, .. } | TransactionInputType::Account { asset, .. } => {
                let payload = match &asset.id.token_id {
                    None => build_transfer_transaction_payload(&input.destination_address, &input.value.to_string()),
                    Some(token_id) => build_token_transfer_transaction_payload(token_id, &input.destination_address, &input.value.to_string())?,
                };

                self.simulate_gas(&input.sender_address, sequence, payload.into(), &input.gas_price.gas_price().to_string()).await
            }
            TransactionInputType::Swap { from_asset: asset, swap_data, .. } => match &swap_data.data.gas_limit {
                Some(gas_limit) => gas_limit.parse::<u64>().map_err(|_| "Invalid Aptos gas limit".into()),
                None => {
                    let payload = build_swap_transaction_payload(&asset.id.token_id, &swap_data.data)?;
                    Ok(self
                        .simulate_gas(&input.sender_address, sequence, payload, &input.gas_price.gas_price().to_string())
                        .await
                        .unwrap_or(DEFAULT_SWAP_MAX_GAS_AMOUNT))
                }
            },
            TransactionInputType::Stake { stake_type, .. } => {
                let payload = build_delegation_pool_transaction_payload(stake_type, &input.value.to_string()).ok_or("Unsupported Aptos stake type")?;
                let gas_used = self.simulate_gas(&input.sender_address, sequence, payload.into(), &input.gas_price.gas_price().to_string()).await?;
                Ok(gas_used.saturating_mul(GAS_LIMIT_MULTIPLIER) / 100)
            }
            TransactionInputType::Generic { .. } | TransactionInputType::Payment { .. } => Ok(DEFAULT_MAX_GAS_AMOUNT),
            TransactionInputType::TokenApprove { .. } | TransactionInputType::Perpetual { .. } | TransactionInputType::Earn { .. } => Err("Unsupported Aptos transaction type".into()),
        }
    }

    pub(crate) async fn get_account_creation_fee(&self, sender: &str, sequence: u64) -> Result<Option<u64>, Box<dyn Error + Send + Sync>> {
        if sequence > 0 || self.has_account_resource(sender).await? {
            return Ok(None);
        }
        Ok(Some(map_account_creation_fee(&self.get_gas_schedule().await?.data)?))
    }

    async fn simulate_gas(&self, sender: &str, sequence: u64, payload: TransactionPayload, gas_price: &str) -> Result<u64, Box<dyn Error + Send + Sync>> {
        map_simulated_transaction(self.simulate_transaction(sender, sequence, payload, gas_price).await?)?.simulated_gas()
    }
}

#[cfg(test)]
mod tests {
    use primitives::hex;
    use std::sync::{Arc, Mutex};

    use chain_traits::{ChainTraits, TransactionFeeEstimate};
    use gem_client::testkit::MockClient;
    use num_bigint::{BigInt, BigUint};
    use primitives::testkit::signer_mock::TEST_PRIVATE_KEY;
    use primitives::{Asset, ChainSigner, Delegation, DelegationValidator, SignerInput, StakeType, TransferAmountInput};

    use super::*;
    use crate::KNOWN_VALIDATOR_POOL;
    use crate::models::{SignedTransaction, SubmitTransactionBcsRequest, TransactionPayloadBCS};
    use crate::signer::{AptosChainSigner, EntryFunctionPayload};

    const TEST_TOKEN_ID: &str = "0x357b0b74bc833e95a115ad22604854d6b0fca151cecd94111770e5d6ffc9dc2b";
    const TEST_TRANSFER_ABI: &[&str] = &["address", "u64"];
    const TEST_FUNGIBLE_TRANSFER_ABI: &[&str] = &["address", "address", "u64"];
    const TEST_DELEGATION_POOL_ABI: &[&str] = &["address", "u64"];

    fn sign(input: &SignerInput) -> SignedTransaction {
        let signed = match &input.input_type {
            TransactionInputType::Transfer { asset } if asset.id.token_id.is_none() => AptosChainSigner.sign_transfer(input, &TEST_PRIVATE_KEY).unwrap(),
            TransactionInputType::Transfer { .. } => AptosChainSigner.sign_token_transfer(input, &TEST_PRIVATE_KEY).unwrap(),
            _ => AptosChainSigner.sign_stake(input, &TEST_PRIVATE_KEY).unwrap().remove(0),
        };
        let request: SubmitTransactionBcsRequest = serde_json::from_str(&signed).unwrap();
        bcs::from_bytes(&hex::decode(request.bcs).unwrap()).unwrap()
    }

    async fn assert_signs_simulated_payload(input_type: TransactionInputType, has_account: bool, abi: &[&str], max_gas_amount: u64) {
        let simulated = Arc::new(Mutex::new(None));
        let client = AptosClient::mock_with_simulation(5075, has_account, simulated.clone());
        let input = TransactionLoadInput {
            input_type,
            value: BigUint::from(1_102_185_008u64),
            gas_price: GasPriceType::regular(BigInt::from(100u64)),
            ..TransactionLoadInput::mock_aptos_token_transfer(TEST_TOKEN_ID)
        };

        let load = client.get_transaction_load(input.clone()).await.unwrap();
        let signed = sign(&SignerInput::new(TransactionLoadInput { metadata: load.metadata, ..input }, load.fee));

        let simulated = simulated.lock().unwrap().take().unwrap();
        let simulated = serde_json::from_value::<EntryFunctionPayload>(simulated).unwrap().to_entry_function(Some(abi)).unwrap();

        assert_eq!(signed.raw_tx.payload, TransactionPayloadBCS::EntryFunction(simulated));
        assert_eq!(signed.raw_tx.max_gas_amount, max_gas_amount);
    }

    #[tokio::test]
    async fn test_get_transaction_load_first_send_max_amount() {
        let balance = 55_000_000u64;
        let client = AptosClient::mock_with_simulation(5075, false, Arc::default());
        let input = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Aptos) },
            value: BigUint::from(balance),
            gas_price: GasPriceType::regular(BigInt::from(100u64)),
            is_max_value: true,
            ..TransactionLoadInput::mock_aptos_token_transfer(TEST_TOKEN_ID)
        };

        let load = client.get_transaction_load(input.clone()).await.unwrap();
        let amount = TransferAmountInput {
            input_type: input.input_type.clone(),
            value: BigInt::from(balance),
            available_value: BigInt::from(balance),
            fee_asset: AssetId::from_chain(Chain::Aptos),
            fee_asset_balance: BigInt::from(balance),
            fee: load.fee.fee.clone(),
            is_max_amount: true,
            destination_account_exists: None,
        }
        .calculate()
        .unwrap();
        let value = BigUint::try_from(amount.value).unwrap();
        let signed = sign(&SignerInput::new(
            TransactionLoadInput {
                value,
                metadata: load.metadata,
                ..input.clone()
            },
            load.fee,
        ));
        let signed_amount = balance - signed.raw_tx.max_gas_amount * signed.raw_tx.gas_unit_price;
        let transfer = build_transfer_transaction_payload(&input.destination_address, &signed_amount.to_string()).to_entry_function(Some(TEST_TRANSFER_ABI)).unwrap();

        assert_eq!(signed.raw_tx.max_gas_amount, 5210);
        assert_eq!(signed.raw_tx.payload, TransactionPayloadBCS::EntryFunction(transfer));
    }

    #[tokio::test]
    async fn test_get_transaction_fee_estimates_uses_typical_gas_units() {
        let client = AptosClient::new(MockClient::new().with_get(|_| Ok(br#"{"deprioritized_gas_estimate":100,"gas_estimate":100,"prioritized_gas_estimate":150}"#.to_vec())));

        let estimates = client.get_transaction_fee_estimates().await.unwrap();
        let fee = |estimates: &[TransactionFeeEstimate], priority| estimates.iter().find(|estimate| estimate.priority == priority).unwrap().fee.clone();

        assert_eq!(fee(&estimates.transfer, FeePriority::Normal), BigInt::from(6_300));
        assert_eq!(fee(&estimates.transfer, FeePriority::Fast), BigInt::from(9_450));
        assert_eq!(fee(&estimates.token_transfer.unwrap(), FeePriority::Normal), BigInt::from(15_300));
        assert_eq!(fee(&estimates.swap.unwrap(), FeePriority::Normal), BigInt::from(70_000));
    }

    #[tokio::test]
    async fn test_get_transaction_load_simulates_the_signed_payload() {
        let pool = DelegationValidator::stake(Chain::Aptos, KNOWN_VALIDATOR_POOL.to_string(), String::new(), true, 0.0, 0.0);
        let asset = Asset::from_chain(Chain::Aptos);

        assert_signs_simulated_payload(TransactionInputType::Transfer { asset: asset.clone() }, true, TEST_TRANSFER_ABI, 5075).await;
        assert_signs_simulated_payload(TransactionLoadInput::mock_aptos_token_transfer(TEST_TOKEN_ID).input_type, true, TEST_FUNGIBLE_TRANSFER_ABI, 5075).await;
        assert_signs_simulated_payload(TransactionLoadInput::mock_aptos_token_transfer(TEST_TOKEN_ID).input_type, false, TEST_FUNGIBLE_TRANSFER_ABI, 5210).await;
        assert_signs_simulated_payload(
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Stake(pool.clone()),
            },
            true,
            TEST_DELEGATION_POOL_ABI,
            6090,
        )
        .await;
        assert_signs_simulated_payload(
            TransactionInputType::Stake {
                asset: asset.clone(),
                stake_type: StakeType::Unstake(Delegation::mock_with_validator(pool.clone())),
            },
            true,
            TEST_DELEGATION_POOL_ABI,
            6090,
        )
        .await;
        assert_signs_simulated_payload(
            TransactionInputType::Stake {
                asset,
                stake_type: StakeType::Withdraw(Delegation::mock_with_validator(pool)),
            },
            true,
            TEST_DELEGATION_POOL_ABI,
            6090,
        )
        .await;
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::KNOWN_VALIDATOR_POOL;
    use crate::provider::testkit::{TEST_ADDRESS_STAKING, create_aptos_test_client};
    use num_bigint::BigInt;
    use num_bigint::BigUint;
    use primitives::{Asset, Chain, DelegationValidator, StakeType};
    use serde_json::Value;

    #[tokio::test]
    async fn test_aptos_get_transaction_load_stake() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let metadata = client
            .get_transaction_preload(TransactionPreloadInput {
                input_type: TransactionInputType::Stake {
                    asset: Asset::from_chain(Chain::Aptos),
                    stake_type: StakeType::Stake(DelegationValidator::stake(Chain::Aptos, KNOWN_VALIDATOR_POOL.to_string(), String::new(), true, 0.0, 0.0)),
                },
                sender_address: TEST_ADDRESS_STAKING.to_string(),
                destination_address: KNOWN_VALIDATOR_POOL.to_string(),
                references: vec![],
            })
            .await?;

        let load = client
            .get_transaction_load(TransactionLoadInput {
                input_type: TransactionInputType::Stake {
                    asset: Asset::from_chain(Chain::Aptos),
                    stake_type: StakeType::Stake(DelegationValidator::stake(Chain::Aptos, KNOWN_VALIDATOR_POOL.to_string(), String::new(), true, 0.0, 0.0)),
                },
                sender_address: TEST_ADDRESS_STAKING.to_string(),
                destination_address: KNOWN_VALIDATOR_POOL.to_string(),
                value: BigUint::from(1100000000u64),
                gas_price: GasPriceType::regular(BigInt::from(100u64)),
                memo: None,
                is_max_value: false,
                metadata,
            })
            .await?;

        let TransactionLoadMetadata::Aptos { data: Some(data), .. } = load.metadata else {
            panic!("Expected Aptos transaction load metadata with payload");
        };

        let payload: Value = serde_json::from_str(&data).unwrap();
        assert_eq!(payload["function"], "0x1::delegation_pool::add_stake");
        assert!(load.fee.gas_limit > BigInt::from(0u32));

        Ok(())
    }
}
