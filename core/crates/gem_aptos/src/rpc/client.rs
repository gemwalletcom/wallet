use std::error::Error;

use gem_client::{Client, ClientError, ClientExt};
use primitives::chain::Chain;
use primitives::unix_timestamp;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::models::{
    Account, Block, BlockHeader, DelegationPoolStake, GasFee, GasSchedule, Ledger, Resource, RewardRate, SimulateTransactionQuery, SimulationSignature, Transaction, TransactionPayload, TransactionResponse, TransactionSimulation,
    ValidatorSet, ViewRequest,
};
use crate::rpc::target::AptosTarget;
use crate::{ACCOUNT_RESOURCE_TYPE, FRAMEWORK_ADDRESS, GAS_SCHEDULE_RESOURCE_TYPE, SIMULATION_MAX_GAS_AMOUNT, VALIDATOR_SET_RESOURCE_TYPE};

#[derive(Debug)]
pub struct AptosClient<C: Client> {
    client: C,
    pub chain: Chain,
    pub(crate) archive: Option<Box<AptosClient<C>>>,
}

impl<C: Client> AptosClient<C> {
    pub fn new(client: C) -> Self {
        Self { client, chain: Chain::Aptos, archive: None }
    }

    pub fn with_archive(self, archive: C) -> Self {
        Self {
            archive: Some(Box::new(Self::new(archive))),
            ..self
        }
    }

    pub fn get_chain(&self) -> Chain {
        self.chain
    }

    pub async fn view<R: DeserializeOwned + Send>(&self, request: ViewRequest) -> Result<R, Box<dyn Error + Send + Sync>> {
        Ok(self.client.post(AptosTarget::View, &request).await?)
    }

    pub async fn get_ledger(&self) -> Result<Ledger, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetLedger).await?)
    }

    pub async fn get_block_transactions(&self, block_number: u64) -> Result<Block, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetBlock { height: block_number }).await?)
    }

    pub async fn get_block_header(&self, height: u64) -> Result<BlockHeader, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetBlockHeader { height }).await?)
    }

    pub async fn get_transactions(&self, start: u64, limit: u64) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetTransactions { start, limit }).await?)
    }

    pub async fn get_transactions_by_address(&self, address: String) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetAccountTransactions { address }).await?)
    }

    pub async fn get_account_resource<T: Serialize + DeserializeOwned + Send>(&self, address: String, resource: &str) -> Result<Resource<T>, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetAccountResource { address, resource: resource.to_string() }).await?)
    }

    pub async fn get_account_balance(&self, address: &str, asset_type: &str) -> Result<u64, Box<dyn Error + Send + Sync>> {
        Ok(self
            .client
            .get(AptosTarget::GetAccountBalance {
                address: address.to_string(),
                asset_type: asset_type.to_string(),
            })
            .await?)
    }

    pub async fn get_account(&self, address: &str) -> Result<Account, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetAccount { address: address.to_string() }).await?)
    }

    pub async fn has_account_resource(&self, address: &str) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let target = AptosTarget::GetAccountResource {
            address: address.to_string(),
            resource: ACCOUNT_RESOURCE_TYPE.to_string(),
        };
        match self.client.get::<serde_json::Value>(target).await {
            Ok(_) => Ok(true),
            Err(ClientError::Http { status: 404, .. }) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }

    pub async fn submit_transaction(&self, transaction: Vec<u8>) -> Result<TransactionResponse, Box<dyn Error + Send + Sync>> {
        match self.client.post(AptosTarget::SubmitTransaction, &transaction).await {
            Ok(response) => Ok(response),
            Err(error) => match error.clone().decode_body::<TransactionResponse>() {
                ClientError::Http { body: Some(response), .. } if response.message.is_some() => Ok(response),
                _ => Err(error.into()),
            },
        }
    }

    pub async fn get_transaction_by_hash(&self, hash: &str) -> Result<Transaction, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetTransaction { hash: hash.to_string() }).await?)
    }

    pub async fn get_gas_price(&self) -> Result<GasFee, Box<dyn Error + Send + Sync>> {
        Ok(self.client.get(AptosTarget::GetGasPrice).await?)
    }

    pub async fn simulate_transaction(&self, sender: &str, sequence: u64, payload: TransactionPayload, gas_price: &str, signature: SimulationSignature) -> Result<Vec<Transaction>, Box<dyn Error + Send + Sync>> {
        let expiration = unix_timestamp() + 1_000_000;
        let query = SimulateTransactionQuery {
            estimate_max_gas_amount: match signature {
                SimulationSignature::Sender(_) => true,
                SimulationSignature::FeePayer(_) => false,
            },
            estimate_gas_unit_price: false,
            estimate_prioritized_gas_unit_price: false,
        };
        let simulation = TransactionSimulation {
            expiration_timestamp_secs: expiration.to_string(),
            gas_unit_price: gas_price.to_string(),
            max_gas_amount: SIMULATION_MAX_GAS_AMOUNT.to_string(),
            payload,
            sender: sender.to_string(),
            sequence_number: sequence.to_string(),
            signature,
        };

        Ok(self.client.post(AptosTarget::SimulateTransaction { query }, &simulation).await?)
    }

    pub async fn get_validator_set(&self) -> Result<Resource<ValidatorSet>, Box<dyn Error + Send + Sync>> {
        self.get_account_resource(FRAMEWORK_ADDRESS.to_string(), VALIDATOR_SET_RESOURCE_TYPE).await
    }

    pub async fn get_gas_schedule(&self) -> Result<Resource<GasSchedule>, Box<dyn Error + Send + Sync>> {
        self.get_account_resource(FRAMEWORK_ADDRESS.to_string(), GAS_SCHEDULE_RESOURCE_TYPE).await
    }

    pub async fn get_reward_rate(&self) -> Result<RewardRate, Box<dyn Error + Send + Sync>> {
        self.view(ViewRequest::reward_rate()).await
    }

    pub async fn get_delegation_pool_stake(&self, pool_address: &str, delegator_address: &str) -> Result<DelegationPoolStake, Box<dyn Error + Send + Sync>> {
        self.view(ViewRequest::delegation_pool_stake(pool_address, delegator_address)).await
    }

    pub async fn get_operator_commission_percentage(&self, pool_address: &str) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        self.view(ViewRequest::operator_commission_percentage(pool_address)).await
    }

    pub async fn get_stake_lockup_secs(&self, pool_address: &str) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
        self.view(ViewRequest::stake_lockup_secs(pool_address)).await
    }
}

#[cfg(feature = "rpc")]
mod chain_trait_impls {
    use super::*;
    use async_trait::async_trait;
    use chain_traits::{ChainAccount, ChainPerpetual};

    #[async_trait]
    impl<C: Client> ChainAccount for AptosClient<C> {}

    #[async_trait]
    impl<C: Client> ChainPerpetual for AptosClient<C> {}
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;
    use gem_client::{CONTENT_TYPE, ContentType};
    use serde_json::{Value, json};

    use signer::ED25519_PUBLIC_KEY_LENGTH;

    use super::*;
    use crate::models::TransactionSignature;
    use crate::signer::build_transfer_transaction_payload;

    #[tokio::test]
    async fn test_submit_transaction() {
        let client = AptosClient::new(MockClient::new().with_post_with_headers(|path, body, headers| {
            assert_eq!(path, "/v1/transactions");
            assert_eq!(body, [1, 2, 3]);
            assert_eq!(headers.get(CONTENT_TYPE).map(String::as_str), Some(ContentType::ApplicationAptosBcs.as_ref()));
            Ok(br#"{"hash":"0xhash"}"#.to_vec())
        }));
        let response = client.submit_transaction(vec![1, 2, 3]).await.unwrap();
        assert_eq!(
            response,
            TransactionResponse {
                hash: Some("0xhash".to_string()),
                message: None,
                error_code: None,
                vm_error_code: None,
            }
        );

        let client = AptosClient::new(MockClient::new().with_post(|_, _| {
            Err(ClientError::Http {
                status: 400,
                body: include_bytes!("../../testdata/invalid_transaction_response.json").to_vec(),
            })
        }));
        assert_eq!(
            client.submit_transaction(vec![1, 2, 3]).await.unwrap(),
            TransactionResponse {
                hash: None,
                message: Some("Invalid transaction: Type: Validation Code: MAX_GAS_UNITS_BELOW_MIN_TRANSACTION_GAS_UNITS".to_string()),
                error_code: Some("vm_error".to_string()),
                vm_error_code: Some(14),
            }
        );

        let client = AptosClient::new(MockClient::new().with_post(|_, _| Err(ClientError::Http { status: 502, body: b"Bad Gateway".to_vec() })));
        assert_eq!(client.submit_transaction(vec![1, 2, 3]).await.unwrap_err().to_string(), "HTTP error: status 502");
    }

    #[tokio::test]
    async fn test_simulate_transaction_lets_the_node_cap_gas_only_when_the_sender_pays() {
        let payload = TransactionPayload::from(build_transfer_transaction_payload("0x2", "1"));
        let public_key = [7; ED25519_PUBLIC_KEY_LENGTH];
        let simulate = |signature: SimulationSignature, estimates: bool| {
            let payload = payload.clone();
            async move {
                let client = AptosClient::new(MockClient::new().with_post(move |path, body| {
                    let request = serde_json::from_slice::<Value>(body).unwrap();
                    assert_eq!(
                        path,
                        format!("/v1/transactions/simulate?estimate_max_gas_amount={estimates}&estimate_gas_unit_price=false&estimate_prioritized_gas_unit_price=false")
                    );
                    assert_eq!(request["max_gas_amount"], json!(SIMULATION_MAX_GAS_AMOUNT.to_string()));
                    Ok(br#"[{"success":true,"vm_status":"Executed successfully","gas_used":"5075"}]"#.to_vec())
                }));
                client.simulate_transaction("0x1", 0, payload, "100", signature).await.unwrap()
            }
        };

        let sender = simulate(SimulationSignature::sender(&public_key), true).await;
        let fee_payer = simulate(SimulationSignature::fee_payer(TransactionSignature::unsigned(&public_key)), false).await;

        assert_eq!(sender.iter().map(|transaction| transaction.gas_used).collect::<Vec<_>>(), vec![Some(5075)]);
        assert_eq!(fee_payer.iter().map(|transaction| transaction.gas_used).collect::<Vec<_>>(), vec![Some(5075)]);
    }

    #[tokio::test]
    async fn test_get_delegation_pool_stake() {
        let client = AptosClient::new(MockClient::new().with_post(|path, body| {
            assert_eq!(path, "/v1/view");
            assert_eq!(
                serde_json::from_slice::<Value>(body).unwrap(),
                json!({"function": "0x1::delegation_pool::get_stake", "type_arguments": [], "arguments": ["0xpool", "0xdelegator"]})
            );
            Ok(br#"["1000","200","30"]"#.to_vec())
        }));
        let stake = client.get_delegation_pool_stake("0xpool", "0xdelegator").await.unwrap();
        assert_eq!(stake, DelegationPoolStake::mock(1000, 200, 30));
    }

    #[tokio::test]
    async fn test_get_reward_rate() {
        let client = AptosClient::new(MockClient::new().with_post(|path, body| {
            assert_eq!(path, "/v1/view");
            assert_eq!(serde_json::from_slice::<Value>(body).unwrap(), json!({"function": "0x1::staking_config::reward_rate", "type_arguments": [], "arguments": []}));
            Ok(br#"["999999","168461538461"]"#.to_vec())
        }));
        let reward_rate = client.get_reward_rate().await.unwrap();
        assert_eq!(
            reward_rate,
            RewardRate {
                numerator: 999999,
                denominator: 168461538461
            }
        );
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use serde_json::Value;

    use super::*;
    use crate::provider::preload_mapper::map_gas_limit;
    use crate::provider::testkit::{TEST_ADDRESS_STAKING, create_aptos_test_client};
    use crate::signer::build_transfer_transaction_payload;
    use crate::{KNOWN_VALIDATOR_POOL, NO_ACCOUNT_SIGNATURE_TYPE};

    async fn simulate_unsigned(client: &AptosClient<gem_reqwest::ReqwestClient>, sender: &str, max_gas_amount: u64, gas_price: u64) -> String {
        let payload = serde_json::to_string(&TransactionPayload::from(build_transfer_transaction_payload(KNOWN_VALIDATOR_POOL, "1"))).unwrap();
        let expiration = unix_timestamp() + 600;
        let simulation: Value = serde_json::from_str(&format!(
            r#"{{"sender":"{sender}","sequence_number":"0","max_gas_amount":"{max_gas_amount}","gas_unit_price":"{gas_price}","expiration_timestamp_secs":"{expiration}","payload":{payload},"signature":{{"type":"{NO_ACCOUNT_SIGNATURE_TYPE}"}}}}"#
        ))
        .unwrap();
        let query = SimulateTransactionQuery {
            estimate_max_gas_amount: false,
            estimate_gas_unit_price: false,
            estimate_prioritized_gas_unit_price: false,
        };
        let simulation: Vec<Value> = client.client.post(AptosTarget::SimulateTransaction { query }, &simulation).await.unwrap();
        simulation[0]["vm_status"].as_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn test_aptos_first_send_gas_limit_is_the_node_bound() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_aptos_test_client();
        let sender = format!("0x{}", "5a".repeat(32));
        assert!(!client.has_account_resource(&sender).await?);

        let account_creation_fee = client.get_account_creation_fee(&sender, 0).await?;

        for gas_price in [100, 150, 233] {
            let gas_limit = map_gas_limit(0, gas_price, account_creation_fee);
            assert_eq!(simulate_unsigned(&client, &sender, gas_limit - 1, gas_price).await, "MAX_GAS_UNITS_BELOW_MIN_TRANSACTION_GAS_UNITS", "price {gas_price}");
            assert_eq!(simulate_unsigned(&client, &sender, gas_limit, gas_price).await, "INSUFFICIENT_BALANCE_FOR_TRANSACTION_FEE", "price {gas_price}");
        }
        assert_eq!(client.get_account_creation_fee(TEST_ADDRESS_STAKING, 0).await?, None);

        Ok(())
    }
}
