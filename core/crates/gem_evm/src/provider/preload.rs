use crate::constants::{SWAP_GAS_UNITS, TOKEN_TRANSFER_GAS_LIMIT, TRANSFER_GAS_LIMIT};
use crate::fee_calculator::{get_fee_history_blocks, get_reward_percentiles};
use crate::provider::preload_mapper::{bigint_to_hex_string, bytes_to_hex_string, calculate_gas_limit_with_increase, map_transaction_fee_rates, map_transaction_preload, pending_permit_gas_limit, requested_gas_limit};
use crate::rpc::EthereumProvider;
use crate::transaction_params::{TransactionCalls, transaction_calls};
#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::{ChainTransactionLoad, TransactionFeeOperation};
use gem_client::Client;
#[cfg(feature = "rpc")]
use num_bigint::BigInt;
#[cfg(feature = "rpc")]
use primitives::ContractCallData;
use primitives::GasPriceType;
use primitives::hex;
#[cfg(feature = "rpc")]
use primitives::{AssetId, FeeRate, TransactionFee, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};
#[cfg(feature = "rpc")]
use serde_serializers::bigint::bigint_from_hex_str;
use std::collections::HashMap;
use std::error::Error;

#[cfg(feature = "rpc")]
#[async_trait]
impl<C: Client + Clone> ChainTransactionLoad for EthereumProvider<C> {
    fn transaction_fee_estimate_units(&self, operation: TransactionFeeOperation) -> Option<u64> {
        Some(match operation {
            TransactionFeeOperation::Transfer => TRANSFER_GAS_LIMIT,
            TransactionFeeOperation::TokenTransfer => TOKEN_TRANSFER_GAS_LIMIT,
            TransactionFeeOperation::Swap => SWAP_GAS_UNITS,
        })
    }

    async fn get_transaction_preload(&self, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
        let transaction_count = self.get_transaction_count(&input.sender_address).await?;
        let chain_id = self.chain.to_chain().network_id().to_string();

        map_transaction_preload(&transaction_count, chain_id)
    }

    async fn get_transaction_fee_rates(&self, _input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        let fee_history = self.get_fee_history(get_fee_history_blocks(self.chain), get_reward_percentiles(self.chain).to_vec()).await?;

        map_transaction_fee_rates(self.chain, &fee_history)
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        self.map_transaction_load(input).await
    }
}

#[cfg(feature = "rpc")]
impl<C: Client + Clone> EthereumProvider<C> {
    pub async fn map_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        let calls = match &input.input_type {
            TransactionInputType::Stake { stake_type, .. } => TransactionCalls::Call(self.provider.encode_stake(stake_type, &input.value_as_bigint())?),
            _ => transaction_calls(&input)?,
        };
        let params = calls.first();

        let gas_limit = match pending_permit_gas_limit(&input)?.or_else(|| requested_gas_limit(&input)) {
            Some(gas_limit) => gas_limit,
            None => {
                let estimate = self
                    .estimate_gas(Some(&input.sender_address), &params.to, Some(&bigint_to_hex_string(&params.value)), Some(&bytes_to_hex_string(&params.data)))
                    .await?;
                calculate_gas_limit_with_increase(bigint_from_hex_str(&estimate)?)
            }
        };
        let fee = self.provider.calculate_fee(&input, &calls, &gas_limit).await?;

        let metadata = if let TransactionInputType::Stake { .. } = &input.input_type {
            match input.metadata {
                TransactionLoadMetadata::Evm { nonce, chain_id, .. } => TransactionLoadMetadata::Evm {
                    nonce,
                    chain_id,
                    contract_call: Some(ContractCallData {
                        contract_address: params.to.clone(),
                        call_data: hex::encode(&params.data),
                        approval: None,
                        gas_limit: None,
                    }),
                },
                _ => input.metadata,
            }
        } else {
            input.metadata
        };

        Ok(TransactionLoadData { fee, metadata })
    }
}

#[cfg(feature = "rpc")]
pub fn calculate_fee(input: &TransactionLoadInput, calls: &TransactionCalls, gas_limit: &BigInt) -> Result<TransactionFee, Box<dyn Error + Sync + Send>> {
    let fee_gas_limit = gas_limit + calls.approved_call_gas_limit();
    let fee = input.gas_price.total_fee() * fee_gas_limit;

    Ok(TransactionFee::new_gas_price_type(
        GasPriceType::eip1559(input.gas_price.total_fee(), input.gas_price.priority_fee()),
        fee,
        gas_limit.clone(),
        HashMap::new(),
        AssetId::from_chain(input.input_type.get_asset().chain()),
    ))
}

#[cfg(all(test, feature = "rpc"))]
mod tests {
    use super::*;
    use crate::rpc::EthereumClient;
    use gem_jsonrpc::testkit::mock_jsonrpc_client;
    use primitives::{Asset, AssetId, Chain, EVMChain, TransactionInputType, TransferDataExtra, swap::SwapData};
    use serde_json::Value;

    #[test]
    fn test_calculate_fee_swap_approval_keeps_transaction_gas_limit() -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
        let swap_data = SwapData::mock_with_data_and_approval("0x", Some("200000"));
        let input = TransactionLoadInput::mock_evm(
            TransactionInputType::Swap {
                from_asset: Asset::mock_erc20(),
                to_asset: Asset::from_chain(Chain::Ethereum),
                swap_data,
            },
            "1000000",
        );
        let approval_gas_limit = BigInt::from(80_000u64);
        let swap_gas_limit = BigInt::from(200_000u64);
        let fee = calculate_fee(&input, &transaction_calls(&input)?, &approval_gas_limit)?;

        assert_eq!(fee.gas_limit, approval_gas_limit);
        assert_eq!(fee.fee, input.gas_price.total_fee() * (&approval_gas_limit + swap_gas_limit));
        assert_eq!(fee.fee_asset, AssetId::from_chain(Chain::Ethereum));

        Ok(())
    }

    #[tokio::test]
    async fn test_map_transaction_load_uses_the_requested_gas_limit() -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
        let provider = EthereumProvider::new_rpc_only(EthereumClient::new(mock_jsonrpc_client(|_, _| Ok(Value::from("0xc350"))), EVMChain::Ethereum));
        let load = |gas_limit: Option<u64>| {
            let extra = TransferDataExtra {
                gas_limit: gas_limit.map(BigInt::from),
                ..TransferDataExtra::mock()
            };
            provider.map_transaction_load(TransactionLoadInput::mock_evm(TransactionInputType::mock_generic(Asset::mock_eth(), extra), "0"))
        };

        assert_eq!(load(Some(300_000)).await?.fee.gas_limit, BigInt::from(300_000), "the dapp's gas limit is shown and signed, not the estimate");
        assert_eq!(load(None).await?.fee.gas_limit, BigInt::from(75_000), "without a dapp limit the estimate with its increase is used");

        Ok(())
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, create_arbitrum_test_client, create_ethereum_test_client, create_smartchain_test_client, print_fee_rates};
    use num_bigint::BigInt;
    use num_bigint::BigUint;
    use primitives::{Asset, Chain, FeePriority, GasPriceType, TransactionInputType, TransactionLoadInput};

    #[tokio::test]
    async fn test_ethereum_get_transaction_preload() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ethereum_test_client();
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Ethereum) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(input).await?;

        println!("metadata: {:#?}", metadata);

        assert!(metadata.get_sequence()? > 0);
        assert_eq!(metadata.get_chain_id()?, "1");

        Ok(())
    }

    #[tokio::test]
    async fn test_smartchain_get_transaction_preload() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_smartchain_test_client();
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::SmartChain) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };

        let metadata = client.get_transaction_preload(input).await?;

        println!("metadata: {:#?}", metadata);

        assert!(metadata.get_sequence()? > 0);
        assert_eq!(metadata.get_chain_id()?, "56");

        Ok(())
    }

    #[tokio::test]
    async fn test_ethereum_get_transaction_fee_rates() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ethereum_test_client();
        let input_type = TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Ethereum) };

        let fee_rates = client.get_transaction_fee_rates(input_type).await?;

        print_fee_rates(fee_rates.clone());

        assert_eq!(fee_rates.len(), 3);

        for fee_rate in &fee_rates {
            assert!(fee_rate.gas_price_type.gas_price() > BigInt::from(0));
            assert!(fee_rate.gas_price_type.priority_fee() > BigInt::from(0));
        }

        Ok(())
    }

    #[tokio::test]
    async fn test_arbitrum_get_transaction_fee_rates() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_arbitrum_test_client();
        let input_type = TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Arbitrum) };

        let fee_rates = client.get_transaction_fee_rates(input_type).await?;

        print_fee_rates(fee_rates.clone());

        assert_eq!(fee_rates.len(), 3);

        for fee_rate in &fee_rates {
            assert!(fee_rate.gas_price_type.gas_price() > BigInt::from(0));
            assert!(fee_rate.gas_price_type.priority_fee() > BigInt::from(0));
        }

        Ok(())
    }

    #[tokio::test]
    async fn test_smartchain_get_transaction_fee_rates() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_smartchain_test_client();
        let input_type = TransactionInputType::Transfer { asset: Asset::from_chain(Chain::SmartChain) };

        let fee_rates = client.get_transaction_fee_rates(input_type).await?;

        print_fee_rates(fee_rates.clone());

        assert_eq!(fee_rates.len(), 3);

        for fee_rate in &fee_rates {
            assert!(fee_rate.gas_price_type.gas_price() < BigInt::from(1_000_000_000));
            assert!(fee_rate.gas_price_type.priority_fee() > BigInt::from(0));
        }

        Ok(())
    }

    #[tokio::test]
    async fn test_ethereum_preload_transfer() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ethereum_test_client();

        let preload_input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Ethereum) },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };
        let metadata = client.get_transaction_preload(preload_input.clone()).await?;

        let fee_rates = [FeeRate::new(FeePriority::Normal, GasPriceType::eip1559(BigInt::from(177554820), BigInt::from(100000000)))];

        let gas_price = fee_rates.first().ok_or("No fee rates available")?.gas_price_type.clone();

        let load_input = TransactionLoadInput {
            input_type: preload_input.input_type,
            sender_address: preload_input.sender_address.clone(),
            sender_public_key: None,
            destination_address: preload_input.destination_address.clone(),
            value: BigUint::from(100000000000000u64),
            gas_price,
            memo: None,
            is_max_value: false,
            metadata,
        };

        let load_data = client.get_transaction_load(load_input).await?;

        println!("Transaction load data: {:#?}", load_data);

        assert!(load_data.fee.fee > BigInt::from(372865122u64));

        assert!(load_data.fee.gas_limit == BigInt::from(21000));

        assert!(load_data.metadata.get_sequence()? > 0);
        assert_eq!(load_data.metadata.get_chain_id()?, "1");

        Ok(())
    }

    #[tokio::test]
    async fn test_ethereum_preload_transfer_token() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ethereum_test_client();

        let preload_input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::mock_erc20() },
            sender_address: TEST_ADDRESS.to_string(),
            destination_address: TEST_ADDRESS.to_string(),
            references: vec![],
        };
        let metadata = client.get_transaction_preload(preload_input.clone()).await?;

        let fee_rates = [FeeRate::new(FeePriority::Normal, GasPriceType::eip1559(BigInt::from(177554820), BigInt::from(100000000)))];

        let gas_price = fee_rates.first().ok_or("No fee rates available")?.gas_price_type.clone();

        let load_input = TransactionLoadInput {
            input_type: preload_input.input_type,
            sender_address: preload_input.sender_address.clone(),
            sender_public_key: None,
            destination_address: preload_input.destination_address.clone(),
            value: BigUint::from(1000000u64),
            gas_price,
            memo: None,
            is_max_value: false,
            metadata,
        };

        let load_data = client.get_transaction_load(load_input).await?;

        println!("Token transfer load data: {:#?}", load_data);

        assert!(load_data.fee.fee > BigInt::from(0));
        assert!(load_data.fee.gas_limit > BigInt::from(0));

        assert!(load_data.fee.gas_limit > BigInt::from(21000));
        assert!(load_data.fee.gas_limit < BigInt::from(75000));

        assert!(load_data.metadata.get_sequence()? > 0);
        assert_eq!(load_data.metadata.get_chain_id()?, "1");

        Ok(())
    }
}
