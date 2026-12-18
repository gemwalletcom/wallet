use async_trait::async_trait;
use chain_traits::{ChainTransactionLoad, TransactionFeeOperation};
use std::error::Error;

use gem_client::Client;
use primitives::hex::decode_hex_array;
use primitives::{FeePriority, FeeRate, GasPriceType, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};
use signer::ED25519_PUBLIC_KEY_LENGTH;

use super::preload_mapper::{map_account_creation_fee, map_simulated_transaction, map_transaction_fee, map_transaction_preload};
use crate::models::{GasEstimate, SimulationSignature, TransactionPayload, TransactionSignature};
use crate::provider::payload_builder::{build_delegation_pool_payload_data, build_swap_transaction_payload};
use crate::rpc::client::AptosClient;
use crate::signer::{build_delegation_pool_transaction_payload, build_token_transfer_transaction_payload, build_transfer_transaction_payload};
use crate::{DEFAULT_MAX_GAS_AMOUNT, DEFAULT_SWAP_MAX_GAS_AMOUNT, GAS_LIMIT_MULTIPLIER, SIMULATION_TRANSFER_AMOUNT};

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
        let (gas, account_creation_fee) = futures::try_join!(self.calculate_gas(&input), self.get_account_creation_fee(&input.sender_address, sequence))?;
        let fee = map_transaction_fee(gas, &input.gas_price, account_creation_fee)?;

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
    async fn calculate_gas(&self, input: &TransactionLoadInput) -> Result<GasEstimate, Box<dyn Error + Send + Sync>> {
        match &input.input_type {
            TransactionInputType::Transfer { asset } | TransactionInputType::Withdrawal { asset } | TransactionInputType::Deposit { asset } | TransactionInputType::TransferNft { asset, .. } | TransactionInputType::Account { asset, .. } => {
                let payload = match &asset.id.token_id {
                    None => build_transfer_transaction_payload(&input.destination_address, &SIMULATION_TRANSFER_AMOUNT.to_string()),
                    Some(token_id) => build_token_transfer_transaction_payload(token_id, &input.destination_address, &input.value.to_string())?,
                };

                self.simulate_gas(input, payload.into()).await
            }
            TransactionInputType::Swap { from_asset: asset, swap_data, .. } => match &swap_data.data.gas_limit {
                Some(gas_limit) => Ok(GasEstimate::UpperBound(gas_limit.parse::<u64>().map_err(|_| "Invalid Aptos gas limit")?)),
                None => {
                    let payload = build_swap_transaction_payload(&asset.id.token_id, &swap_data.data)?;
                    Ok(self.simulate_gas(input, payload).await.unwrap_or(GasEstimate::UpperBound(DEFAULT_SWAP_MAX_GAS_AMOUNT)))
                }
            },
            TransactionInputType::Stake { stake_type, .. } => {
                let payload = build_delegation_pool_transaction_payload(stake_type, &input.value.to_string()).ok_or("Unsupported Aptos stake type")?;
                let gas = self.simulate_gas(input, payload.into()).await?;
                Ok(GasEstimate::UpperBound(gas.units().saturating_mul(GAS_LIMIT_MULTIPLIER) / 100))
            }
            TransactionInputType::Generic { .. } | TransactionInputType::Payment { .. } => Ok(GasEstimate::UpperBound(DEFAULT_MAX_GAS_AMOUNT)),
            TransactionInputType::TokenApprove { .. } | TransactionInputType::Perpetual { .. } | TransactionInputType::Earn { .. } => Err("Unsupported Aptos transaction type".into()),
        }
    }

    pub(crate) async fn get_account_creation_fee(&self, sender: &str, sequence: u64) -> Result<Option<u64>, Box<dyn Error + Send + Sync>> {
        if sequence > 0 || self.has_account_resource(sender).await? {
            return Ok(None);
        }
        Ok(Some(map_account_creation_fee(&self.get_gas_schedule().await?.data)?))
    }

    async fn simulate_gas(&self, input: &TransactionLoadInput, payload: TransactionPayload) -> Result<GasEstimate, Box<dyn Error + Send + Sync>> {
        let sequence = input.metadata.get_sequence()?;
        let gas_price = input.gas_price.gas_price().to_string();
        let simulate = |signature| self.simulate_transaction(&input.sender_address, sequence, payload.clone(), &gas_price, signature);
        let Some(public_key) = input.sender_public_key.as_deref() else {
            return Ok(GasEstimate::UpperBound(
                map_simulated_transaction(simulate(SimulationSignature::fee_payer(TransactionSignature::no_account())).await?)?.simulated_gas()?,
            ));
        };
        let public_key = decode_hex_array::<ED25519_PUBLIC_KEY_LENGTH>(public_key)?;

        match map_simulated_transaction(simulate(SimulationSignature::sender(&public_key)).await?)?.simulated_gas() {
            Ok(units) => Ok(GasEstimate::Exact(units)),
            Err(_) => Ok(GasEstimate::UpperBound(
                map_simulated_transaction(simulate(SimulationSignature::fee_payer(TransactionSignature::unsigned(&public_key))).await?)?.simulated_gas()?,
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use chain_traits::{ChainTraits, TransactionFeeEstimate};
    use gem_client::testkit::MockClient;
    use num_bigint::{BigInt, BigUint};
    use primitives::testkit::signer_mock::{TEST_ED25519_PUBLIC_KEY, TEST_PRIVATE_KEY};
    use primitives::{Asset, Chain, ChainSigner, Delegation, DelegationValidator, SignerInput, StakeType, TransferAmountInput};
    use serde_json::{Value, json};

    use super::*;
    use crate::KNOWN_VALIDATOR_POOL;
    use crate::models::{SignedTransaction, TransactionAuthenticator, TransactionPayloadBCS};
    use crate::provider::transaction_broadcast_mapper::map_transaction_broadcast_request;
    use crate::signer::{AptosChainSigner, EntryFunctionPayload};

    const TEST_TOKEN_ID: &str = "0x357b0b74bc833e95a115ad22604854d6b0fca151cecd94111770e5d6ffc9dc2b";
    const TEST_TRANSFER_ABI: &[&str] = &["address", "u64"];
    const TEST_FUNGIBLE_TRANSFER_ABI: &[&str] = &["address", "address", "u64"];
    const TEST_DELEGATION_POOL_ABI: &[&str] = &["address", "u64"];
    const TEST_BALANCE: u64 = 55_000_000;

    type Simulations = Arc<Mutex<Vec<(String, Value)>>>;

    fn sign(input: &SignerInput) -> SignedTransaction {
        let signed = match &input.input_type {
            TransactionInputType::Transfer { asset } if asset.id.token_id.is_none() => AptosChainSigner.sign_transfer(input, &TEST_PRIVATE_KEY).unwrap(),
            TransactionInputType::Transfer { .. } => AptosChainSigner.sign_token_transfer(input, &TEST_PRIVATE_KEY).unwrap(),
            _ => AptosChainSigner.sign_stake(input, &TEST_PRIVATE_KEY).unwrap().remove(0),
        };
        bcs::from_bytes(&map_transaction_broadcast_request(&signed).unwrap()).unwrap()
    }

    fn transfer_input(input_type: TransactionInputType) -> TransactionLoadInput {
        TransactionLoadInput {
            input_type,
            value: BigUint::from(TEST_BALANCE),
            gas_price: GasPriceType::regular(BigInt::from(100u64)),
            ..TransactionLoadInput::mock_aptos_token_transfer(TEST_TOKEN_ID)
        }
    }

    fn native_transfer() -> TransactionLoadInput {
        transfer_input(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Aptos) })
    }

    fn simulated_payload(simulations: &Simulations, abi: &[&str]) -> TransactionPayloadBCS {
        let payload = simulations.lock().unwrap()[0].1["payload"].clone();
        TransactionPayloadBCS::EntryFunction(serde_json::from_value::<EntryFunctionPayload>(payload).unwrap().to_entry_function(Some(abi)).unwrap())
    }

    async fn assert_signs_simulated_payload(input_type: TransactionInputType, has_account: bool, abi: &[&str], max_gas_amount: u64) {
        let simulations = Simulations::default();
        let client = AptosClient::mock_with_simulation(Some(5075), 5076, has_account, simulations.clone());
        let input = TransactionLoadInput {
            value: BigUint::from(1_102_185_008u64),
            ..transfer_input(input_type)
        };

        let load = client.get_transaction_load(input.clone()).await.unwrap();
        let signed = sign(&SignerInput::new(TransactionLoadInput { metadata: load.metadata, ..input }, load.fee));

        assert_eq!(signed.raw_tx.payload, simulated_payload(&simulations, abi));
        assert_eq!(signed.raw_tx.max_gas_amount, max_gas_amount);
    }

    #[tokio::test]
    async fn test_get_transaction_load_first_send_max_amount() {
        let client = AptosClient::mock_with_simulation(Some(5075), 5076, false, Simulations::default());
        let input = native_transfer();

        let load = client.get_transaction_load(input.clone()).await.unwrap();
        let amount = TransferAmountInput {
            fee: load.fee.fee.clone(),
            is_max_amount: true,
            ..TransferAmountInput::mock(input.input_type.clone(), TEST_BALANCE, TEST_BALANCE, TEST_BALANCE)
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
        let transfer = build_transfer_transaction_payload(&input.destination_address, &(TEST_BALANCE - 5075 * 100).to_string())
            .to_entry_function(Some(TEST_TRANSFER_ABI))
            .unwrap();

        assert_eq!(signed.raw_tx.max_gas_amount, 5210);
        assert_eq!(signed.raw_tx.payload, TransactionPayloadBCS::EntryFunction(transfer));
    }

    #[tokio::test]
    async fn test_get_transaction_load_simulates_the_transaction_it_signs() {
        let simulations = Simulations::default();
        let client = AptosClient::mock_with_simulation(Some(5075), 5076, true, simulations.clone());
        let input = native_transfer();

        let load = client.get_transaction_load(input.clone()).await.unwrap();
        let signed = sign(&SignerInput::new(TransactionLoadInput { metadata: load.metadata, ..input.clone() }, load.fee.clone()));
        let TransactionAuthenticator::Ed25519(authenticator) = signed.authenticator;
        let (path, request) = simulations.lock().unwrap()[0].clone();
        let transfer = build_transfer_transaction_payload(&input.destination_address, &SIMULATION_TRANSFER_AMOUNT.to_string())
            .to_entry_function(Some(TEST_TRANSFER_ABI))
            .unwrap();

        assert_eq!(simulations.lock().unwrap().len(), 1);
        assert!(path.contains("estimate_max_gas_amount=true"), "the sender pays, so the node caps the gas at the sender's balance");
        assert_eq!(
            request["signature"],
            json!({
                "type": "ed25519_signature",
                "public_key": primitives::hex::encode_with_0x(&authenticator.public_key),
                "signature": format!("0x{}", "00".repeat(authenticator.signature.len())),
            })
        );
        assert_eq!(primitives::hex::encode(&authenticator.public_key), TEST_ED25519_PUBLIC_KEY);
        assert_eq!(simulated_payload(&simulations, TEST_TRANSFER_ABI), TransactionPayloadBCS::EntryFunction(transfer));
        assert_eq!(load.fee.fee, BigInt::from(5075 * 100));
        assert_eq!(load.fee.gas_limit, BigInt::from(5075));
    }

    #[tokio::test]
    async fn test_get_transaction_load_sender_who_cannot_pay_gets_the_gas_limit_as_fee() {
        let simulations = Simulations::default();
        let client = AptosClient::mock_with_simulation(None, 5076, false, simulations.clone());

        let load = client.get_transaction_load(native_transfer()).await.unwrap();
        let simulations = simulations.lock().unwrap().clone();

        assert_eq!(load.fee.gas_limit, BigInt::from(5210));
        assert_eq!(load.fee.fee, BigInt::from(5210 * 100));
        assert_eq!(simulations.len(), 2);
        assert!(simulations[1].0.contains("estimate_max_gas_amount=false"));
        assert_eq!(simulations[1].1["signature"]["type"], json!("fee_payer_signature"));
        assert_eq!(simulations[1].1["signature"]["sender"], simulations[0].1["signature"]);
    }

    #[tokio::test]
    async fn test_get_transaction_load_without_a_stored_public_key_measures_a_sponsored_stand_in() {
        let simulations = Simulations::default();
        let client = AptosClient::mock_with_simulation(Some(5075), 5076, true, simulations.clone());

        let load = client
            .get_transaction_load(TransactionLoadInput {
                sender_public_key: None,
                ..native_transfer()
            })
            .await
            .unwrap();
        let simulations = simulations.lock().unwrap().clone();

        assert_eq!(load.fee.gas_limit, BigInt::from(5076));
        assert_eq!(load.fee.fee, BigInt::from(5076 * 100));
        assert_eq!(simulations.len(), 1);
        assert_eq!(simulations[0].1["signature"]["type"], json!("fee_payer_signature"));
        assert_eq!(simulations[0].1["signature"]["sender"]["type"], json!(crate::NO_ACCOUNT_SIGNATURE_TYPE));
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
    use crate::provider::testkit::{TEST_ADDRESS, TEST_ADDRESS_STAKING, TEST_PUBLIC_KEY_STAKING, create_aptos_test_client};
    use num_bigint::BigInt;
    use num_bigint::BigUint;
    use primitives::{Asset, Chain, DelegationValidator, StakeType};
    use serde_json::Value;

    async fn load(input_type: TransactionInputType, destination_address: &str, value: u64) -> Result<TransactionLoadData, Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let metadata = client
            .get_transaction_preload(TransactionPreloadInput {
                input_type: input_type.clone(),
                sender_address: TEST_ADDRESS_STAKING.to_string(),
                destination_address: destination_address.to_string(),
                references: vec![],
            })
            .await?;

        client
            .get_transaction_load(TransactionLoadInput {
                input_type,
                sender_address: TEST_ADDRESS_STAKING.to_string(),
                sender_public_key: Some(TEST_PUBLIC_KEY_STAKING.to_string()),
                destination_address: destination_address.to_string(),
                value: BigUint::from(value),
                gas_price: GasPriceType::regular(BigInt::from(100u64)),
                memo: None,
                is_max_value: false,
                metadata,
            })
            .await
    }

    #[tokio::test]
    async fn test_aptos_get_transaction_load_stake() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let stake_type = StakeType::Stake(DelegationValidator::stake(Chain::Aptos, KNOWN_VALIDATOR_POOL.to_string(), String::new(), true, 0.0, 0.0));
        let load = load(
            TransactionInputType::Stake {
                asset: Asset::from_chain(Chain::Aptos),
                stake_type,
            },
            KNOWN_VALIDATOR_POOL,
            1100000000,
        )
        .await?;

        let TransactionLoadMetadata::Aptos { data: Some(data), .. } = load.metadata else {
            panic!("Expected Aptos transaction load metadata with payload");
        };

        let payload: Value = serde_json::from_str(&data).unwrap();
        assert_eq!(payload["function"], "0x1::delegation_pool::add_stake");
        assert!(load.fee.gas_limit > BigInt::from(0u32));

        Ok(())
    }

    #[tokio::test]
    async fn test_aptos_get_transaction_load_transfer_charges_the_simulated_gas() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let load = load(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Aptos) }, TEST_ADDRESS, 1).await?;

        assert!(load.fee.gas_limit > BigInt::from(0u32));
        assert_eq!(load.fee.fee, load.fee.gas_limit * BigInt::from(100u64));

        Ok(())
    }
}
