use std::error::Error;

use async_trait::async_trait;
use chain_traits::{ChainTransactionLoad, TransactionFeeOperation};
use futures::{TryFutureExt, try_join};
use gem_client::Client;
use num_bigint::BigInt;
use primitives::{FeeRate, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};

use crate::{
    address::{address_to_public_key, is_named_account},
    constants::{FUNGIBLE_TOKEN_FUNCTION_CALL_GAS, TRANSFER_GAS_UNITS},
    models::StorageBalanceBounds,
    provider::{
        preload_mapper::{map_transaction_fee, map_transaction_preload},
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
        let public_key = address_to_public_key(&input.sender_address)?;
        let (access_key, block, is_destination_address_exist) = try_join!(
            self.get_account_access_key(&input.sender_address, &public_key).err_into(),
            self.get_latest_block().err_into(),
            self.recipient_account_exists(&input.destination_address)
        )?;
        Ok(map_transaction_preload(&access_key, &block, is_destination_address_exist))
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
    async fn recipient_account_exists(&self, address: &str) -> Result<Option<bool>, Box<dyn Error + Sync + Send>> {
        if !is_named_account(address) {
            return Ok(None);
        }
        Ok(Some(self.account_exists(address).await?))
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
    use primitives::{Asset, Chain};
    use serde_json::Value;

    use super::*;
    use crate::provider::testkit::TEST_ADDRESS;
    use crate::rpc::NearClient;

    const ACCESS_KEY: &str = include_str!("../../testdata/access_key_full_access.json");
    const FINAL_BLOCK: &str = include_str!("../../testdata/block_final.json");

    #[tokio::test]
    async fn test_get_transaction_preload() {
        let unknown_account = include_str!("../../testdata/account_unknown.json");
        let existing_account = include_str!("../../testdata/balance_coin.json");
        for (destination, account, is_destination_address_exist) in [
            ("gem-typo-recipient.near", unknown_account, Some(false)),
            ("h3rman.near", existing_account, Some(true)),
            ("e3ac115fd911eb985ffd884ee60302c84dc94df52127ccde8d6fb97ad6d22945", unknown_account, None),
            ("0x85f17cf997934a597031b2e18a9ab6ebd4b9f6a4", unknown_account, None),
        ] {
            let client = MockClient::new().with_post(move |_, body| {
                let request: Value = serde_json::from_slice(body).unwrap();
                let response = match (request["method"].as_str().unwrap(), request["params"]["request_type"].as_str()) {
                    ("query", Some("view_account")) => account,
                    ("query", Some("view_access_key")) => ACCESS_KEY,
                    ("block", None) => FINAL_BLOCK,
                    (method, request_type) => panic!("unexpected RPC request: {method} {request_type:?}"),
                };
                Ok(response.as_bytes().to_vec())
            });
            let provider = NearProvider::new_rpc_only(NearClient::new(JsonRpcClient::new(client)));
            let input = TransactionPreloadInput {
                input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Near) },
                sender_address: TEST_ADDRESS.to_string(),
                destination_address: destination.to_string(),
                references: vec![],
            };

            let metadata = provider.get_transaction_preload(input).await.unwrap();

            assert_eq!(metadata.get_is_destination_address_exist().ok(), is_destination_address_exist, "{destination}");
        }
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
