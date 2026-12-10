use std::error::Error;

use async_trait::async_trait;
use chain_traits::{ChainTransactionLoad, TransactionFeeOperation};
use futures::{TryFutureExt, try_join};
use gem_client::Client;
use num_bigint::BigInt;
use primitives::{FeeRate, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};

use crate::{
    address::address_to_public_key,
    constants::{FUNGIBLE_TOKEN_FUNCTION_CALL_GAS, TRANSFER_GAS_UNITS},
    models::{AccountAccessKeyEntry, StorageBalanceBounds},
    provider::{
        preload_mapper::{has_ml_dsa_access_key, map_ml_dsa_access_key, map_transaction_fee, map_transaction_preload},
        state_mapper::map_gas_price_to_priorities,
    },
    rpc::NearProvider,
};

#[async_trait]
impl<C: Client + Clone> ChainTransactionLoad for NearProvider<C> {
    fn transaction_fee_estimate_units(&self, operation: TransactionFeeOperation) -> Option<u64> {
        Some(match operation {
            TransactionFeeOperation::Transfer | TransactionFeeOperation::Swap => TRANSFER_GAS_UNITS,
            TransactionFeeOperation::TokenTransfer => FUNGIBLE_TOKEN_FUNCTION_CALL_GAS,
        })
    }

    async fn get_transaction_preload(&self, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
        let (access_key, block) = try_join!(self.get_signer_access_key(&input), self.get_latest_block().err_into())?;
        Ok(map_transaction_preload(&access_key, &block))
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        let destination_address = input.input_type.swap_to_address().unwrap_or(&input.destination_address);
        let (protocol_config, token_account_creation_deposit) = try_join!(
            self.get_protocol_config().err_into(),
            self.token_account_creation_deposit(input.input_type.get_asset().id.token_id.as_deref(), destination_address)
        )?;
        Ok(TransactionLoadData {
            fee: map_transaction_fee(&input, destination_address, &protocol_config, token_account_creation_deposit),
            metadata: input.metadata,
        })
    }

    async fn get_transaction_fee_rates(&self, _input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        let gas_price = self.get_gas_price().await?;
        map_gas_price_to_priorities(&gas_price)
    }
}

impl<C: Client + Clone> NearProvider<C> {
    async fn get_signer_access_key(&self, input: &TransactionPreloadInput) -> Result<AccountAccessKeyEntry, Box<dyn Error + Sync + Send>> {
        let address = input.sender_address.as_str();
        if let TransactionInputType::Account { .. } = &input.input_type
            && has_ml_dsa_access_key(self.get_account_access_keys(address).await?)
        {
            return Err("NEAR account already has a post-quantum key".into());
        }
        let public_key = address_to_public_key(address)?;
        match self.get_account_access_key(address, &public_key).await {
            Ok(access_key) => Ok(AccountAccessKeyEntry { public_key, access_key }),
            Err(error) => map_ml_dsa_access_key(self.get_account_access_keys(address).await?).ok_or_else(|| error.into()),
        }
    }

    async fn token_account_creation_deposit(&self, token_id: Option<&str>, account_id: &str) -> Result<Option<BigInt>, Box<dyn Error + Sync + Send>> {
        let Some(token_id) = token_id else {
            return Ok(None);
        };
        let balance: Option<serde_json::Value> = self.call_function(token_id, "storage_balance_of", &serde_json::json!({ "account_id": account_id })).await?;
        if balance.is_some() {
            return Ok(None);
        }
        let bounds: StorageBalanceBounds = self.call_function(token_id, "storage_balance_bounds", &serde_json::json!({})).await?;
        Ok(Some(BigInt::from(bounds.min.parse::<u128>()?)))
    }
}

#[cfg(test)]
mod tests {
    use gem_client::testkit::MockClient;
    use gem_jsonrpc::client::JsonRpcClient;
    use primitives::{AccountDataType, Asset, Chain};

    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, TEST_ML_DSA_ACCESS_KEY};
    use crate::rpc::NearClient;

    #[tokio::test]
    async fn test_get_transaction_preload_upgraded_account() {
        let client = MockClient::new().with_post(|_, body| {
            let body = String::from_utf8_lossy(body);
            let response = match (body.contains("view_access_key_list"), body.contains("view_access_key")) {
                (true, _) => include_str!("../../testdata/access_key_list_ml_dsa.json"),
                (false, true) => include_str!("../../testdata/access_key_missing.json"),
                (false, false) => include_str!("../../testdata/block_final.json"),
            };
            Ok(response.as_bytes().to_vec())
        });
        let provider = NearProvider::new_rpc_only(NearClient::new(JsonRpcClient::new(client)));
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Near) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };

        let TransactionLoadMetadata::Near { sequence, public_key, .. } = provider.get_transaction_preload(input).await.unwrap() else {
            panic!("Expected Near metadata");
        };

        assert_eq!(sequence, 227727504000003);
        assert_eq!(public_key, TEST_ML_DSA_ACCESS_KEY);
    }

    #[tokio::test]
    async fn test_get_transaction_preload_refuses_upgrade_with_ml_dsa_key() {
        let client = MockClient::new().with_post(|_, body| {
            let response = match String::from_utf8_lossy(body).contains("view_access_key_list") {
                true => include_str!("../../testdata/access_key_list_ml_dsa.json"),
                false => include_str!("../../testdata/block_final.json"),
            };
            Ok(response.as_bytes().to_vec())
        });
        let provider = NearProvider::new_rpc_only(NearClient::new(JsonRpcClient::new(client)));
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Account {
                asset: Asset::from_chain(Chain::Near),
                account_type: AccountDataType::Upgrade,
            },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };

        assert_eq!(provider.get_transaction_preload(input).await.unwrap_err().to_string(), "NEAR account already has a post-quantum key");
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, create_near_test_client};
    use num_bigint::BigUint;
    use primitives::{Asset, AssetType, Chain, FeeOption, GasPriceType, SwapProvider, TransactionInputType, asset_constants::NEAR_USDT_ASSET_ID, swap::SwapData};

    #[tokio::test]
    async fn test_near_token_swap_load_includes_registration() -> Result<(), Box<dyn Error + Send + Sync>> {
        let client = create_near_test_client();
        let deposit_address = "gemwallet-near-token-registration-test-20260812.near";
        let from_asset = Asset::new(NEAR_USDT_ASSET_ID.clone(), "Tether".to_string(), "USDT".to_string(), 6, AssetType::TOKEN);
        let input_type = TransactionInputType::Swap {
            from_asset,
            to_asset: Asset::from_chain(Chain::Near),
            swap_data: SwapData::mock_transfer(SwapProvider::NearIntents, "1000000", "1", deposit_address),
        };
        let metadata = client
            .get_transaction_preload(TransactionPreloadInput {
                input_type: input_type.clone(),
                sender_address: TEST_ADDRESS.to_string(),
                destination_address: TEST_ADDRESS.to_string(),
                references: vec![],
            })
            .await?;
        let load = client
            .get_transaction_load(TransactionLoadInput {
                input_type,
                sender_address: TEST_ADDRESS.to_string(),
                destination_address: TEST_ADDRESS.to_string(),
                value: BigUint::from(1000000u64),
                gas_price: GasPriceType::regular(100_000_000u64),
                memo: None,
                is_max_value: false,
                metadata,
            })
            .await?;

        assert!(load.fee.options.get(&FeeOption::TokenAccountCreation).is_some_and(|deposit| deposit > &BigInt::ZERO));
        Ok(())
    }
}
