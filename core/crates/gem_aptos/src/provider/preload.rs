use async_trait::async_trait;
use chain_traits::{ChainTransactionLoad, TransactionFeeOperation};
use std::error::Error;

use gem_client::Client;
use primitives::{AssetId, Chain, FeePriority, FeeRate, GasPriceType, TransactionFee, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};

use super::preload_mapper::{map_account_creation_fee, map_gas_limit, map_simulated_transaction, map_transaction_preload};
use crate::models::{Features, GasSchedule, TransactionPayload};
use crate::provider::payload_builder::{build_delegation_pool_payload_data, build_swap_transaction_payload};
use crate::rpc::client::AptosClient;
use crate::signer::{build_delegation_pool_transaction_payload, build_token_transfer_transaction_payload, build_transfer_transaction_payload};
use crate::{DEFAULT_MAX_GAS_AMOUNT, DEFAULT_SWAP_MAX_GAS_AMOUNT, FEATURES_RESOURCE_TYPE, GAS_LIMIT_MULTIPLIER, GAS_SCHEDULE_RESOURCE_TYPE};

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
        let gas_price = u64::try_from(input.gas_price.gas_price()).map_err(|_| "Invalid Aptos gas price")?;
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

    async fn get_account_creation_fee(&self, sender: &str, sequence: u64) -> Result<Option<u64>, Box<dyn Error + Send + Sync>> {
        if sequence > 0 || self.has_account_resource(sender).await? {
            return Ok(None);
        }
        let (gas_schedule, features) = futures::try_join!(
            self.get_account_resource::<GasSchedule>("0x1".to_string(), GAS_SCHEDULE_RESOURCE_TYPE),
            self.get_account_resource::<Features>("0x1".to_string(), FEATURES_RESOURCE_TYPE),
        )?;
        map_account_creation_fee(&gas_schedule.data, &features.data)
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
    use serde_json::Value;

    use super::*;
    use crate::KNOWN_VALIDATOR_POOL;
    use crate::models::{SignedTransaction, SubmitTransactionBcsRequest, TransactionPayloadBCS};
    use crate::signer::{AptosChainSigner, EntryFunctionPayload};

    const TEST_TOKEN_ID: &str = "0x357b0b74bc833e95a115ad22604854d6b0fca151cecd94111770e5d6ffc9dc2b";
    const TEST_TRANSFER_ABI: &[&str] = &["address", "u64"];
    const TEST_FUNGIBLE_TRANSFER_ABI: &[&str] = &["address", "address", "u64"];
    const TEST_DELEGATION_POOL_ABI: &[&str] = &["address", "u64"];

    fn mock_client(gas_used: u64, has_account: bool, simulated: Arc<Mutex<Option<Value>>>) -> AptosClient<MockClient> {
        AptosClient::new(
            MockClient::new()
                .with_post(move |_, body| {
                    *simulated.lock().unwrap() = Some(serde_json::from_slice::<Value>(body).unwrap()["payload"].clone());
                    Ok(format!(r#"[{{"success":true,"vm_status":"Executed successfully","gas_used":"{gas_used}"}}]"#).into_bytes())
                })
                .with_get(move |path| match path {
                    "/v1/accounts/0x1/resource/0x1::account::Account" if has_account => Ok(br#"{"type":"0x1::account::Account","data":{}}"#.to_vec()),
                    "/v1/accounts/0x1/resource/0x1::account::Account" => Err(gem_client::ClientError::Http {
                        status: 404,
                        body: br#"{"error_code":"resource_not_found"}"#.to_vec(),
                    }),
                    "/v1/accounts/0x1/resource/0x1::gas_schedule::GasScheduleV2" => Ok(include_bytes!("../../testdata/gas_schedule.json").to_vec()),
                    "/v1/accounts/0x1/resource/0x1::features::Features" => Ok(include_bytes!("../../testdata/features.json").to_vec()),
                    path => panic!("unexpected request {path}"),
                }),
        )
    }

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
        let client = mock_client(5075, has_account, simulated.clone());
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

    async fn max_send(asset: Asset, balance: u64, gas_used: u64, gas_price: u64, has_account: bool, sequence: u64) -> (SignedTransaction, BigInt) {
        let client = mock_client(gas_used, has_account, Arc::new(Mutex::new(None)));
        let input = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: asset.clone() },
            value: BigUint::from(balance),
            gas_price: GasPriceType::regular(BigInt::from(gas_price)),
            is_max_value: true,
            metadata: TransactionLoadMetadata::Aptos { sequence, data: None },
            ..TransactionLoadInput::mock_aptos_token_transfer(TEST_TOKEN_ID)
        };
        let load = client.get_transaction_load(input.clone()).await.unwrap();
        let amount = TransferAmountInput {
            input_type: input.input_type.clone(),
            value: BigInt::from(balance),
            available_value: BigInt::from(balance),
            fee_asset: AssetId::from_chain(Chain::Aptos),
            fee_asset_balance: BigInt::from(55_000_000u64),
            fee: load.fee.fee.clone(),
            is_max_amount: true,
            destination_account_exists: None,
        }
        .calculate()
        .unwrap();
        let value = BigUint::try_from(amount.value.clone()).unwrap();
        let signed = sign(&SignerInput::new(TransactionLoadInput { value, metadata: load.metadata, ..input }, load.fee));
        (signed, amount.value)
    }

    #[tokio::test]
    async fn test_max_send_leaves_exactly_the_signed_gas() {
        let apt = Asset::from_chain(Chain::Aptos);
        let usdt = TransactionLoadInput::mock_aptos_token_transfer(TEST_TOKEN_ID).input_type.get_asset().clone();
        let balance = 55_000_000u64;

        for (gas_used, gas_price, has_account, sequence, max_gas_amount) in [
            (5075, 100, false, 0, 5210),
            (63, 100, false, 0, 5210),
            (63, 150, false, 0, 3477),
            (10638, 100, false, 0, 10638),
            (63, 100, true, 0, 63),
            (63, 100, true, 7, 63),
        ] {
            let (signed, value) = max_send(apt.clone(), balance, gas_used, gas_price, has_account, sequence).await;
            let case = format!("gas_used {gas_used} price {gas_price} has_account {has_account} sequence {sequence}");
            assert_eq!(signed.raw_tx.max_gas_amount, max_gas_amount, "{case}");
            assert_eq!(signed.raw_tx.gas_unit_price, gas_price, "{case}");
            assert_eq!(
                value + BigInt::from(signed.raw_tx.max_gas_amount * signed.raw_tx.gas_unit_price),
                BigInt::from(balance),
                "the node reserves max_gas_amount x gas_unit_price before the transfer, so a max send must leave exactly that: {case}"
            );
        }

        let (signed, value) = max_send(usdt, 6_900_000, 5075, 100, false, 0).await;
        assert_eq!(value, BigInt::from(6_900_000u64), "a max token send keeps the whole token balance, the fee is paid in APT");
        assert_eq!(signed.raw_tx.max_gas_amount, 5210);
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
    use crate::provider::testkit::{TEST_ADDRESS_STAKING, create_aptos_test_client};
    use crate::{KNOWN_VALIDATOR_POOL, NO_ACCOUNT_SIGNATURE_TYPE};
    use num_bigint::BigInt;
    use num_bigint::BigUint;
    use primitives::{Asset, Chain, DelegationValidator, StakeType};
    use serde_json::Value;

    async fn simulate_unsigned(client: &AptosClient<gem_reqwest::ReqwestClient>, sender: &str, max_gas_amount: u64, gas_price: u64) -> String {
        let payload = serde_json::to_string(&TransactionPayload::from(build_transfer_transaction_payload(KNOWN_VALIDATOR_POOL, "1"))).unwrap();
        let expiration = primitives::unix_timestamp() + 600;
        let simulation: Value = serde_json::from_str(&format!(
            r#"{{"sender":"{sender}","sequence_number":"0","max_gas_amount":"{max_gas_amount}","gas_unit_price":"{gas_price}","expiration_timestamp_secs":"{expiration}","payload":{payload},"signature":{{"type":"{NO_ACCOUNT_SIGNATURE_TYPE}"}}}}"#
        ))
        .unwrap();
        let query = crate::models::SimulateTransactionQuery {
            estimate_max_gas_amount: false,
            estimate_gas_unit_price: false,
            estimate_prioritized_gas_unit_price: false,
        };
        let simulation: Vec<Value> = gem_client::ClientExt::post(&client.client, crate::rpc::target::AptosTarget::SimulateTransaction { query }, &simulation).await.unwrap();
        simulation[0]["vm_status"].as_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn test_aptos_first_send_gas_limit_is_the_node_bound() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let sender = format!("0x{}", "5a".repeat(32));
        assert!(!client.has_account_resource(&sender).await?);

        let account_creation_fee = client.get_account_creation_fee(&sender, 0).await?;
        assert!(account_creation_fee.is_some());

        for gas_price in [100, 150, 233] {
            let gas_limit = map_gas_limit(0, gas_price, account_creation_fee);
            assert_eq!(simulate_unsigned(&client, &sender, gas_limit - 1, gas_price).await, "MAX_GAS_UNITS_BELOW_MIN_TRANSACTION_GAS_UNITS", "price {gas_price}");
            assert_eq!(simulate_unsigned(&client, &sender, gas_limit, gas_price).await, "INSUFFICIENT_BALANCE_FOR_TRANSACTION_FEE", "price {gas_price}");
        }
        assert_eq!(client.get_account_creation_fee(TEST_ADDRESS_STAKING, 0).await?, None, "an address with an account");

        Ok(())
    }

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
