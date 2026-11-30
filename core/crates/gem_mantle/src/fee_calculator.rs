use std::error::Error;

use alloy_primitives::U256;
use async_trait::async_trait;
use futures::future::try_join_all;
use futures::try_join;
use gem_client::Client;
use gem_evm::provider::preload;
use gem_evm::rpc::{EthereumClient, EvmFeeCalculator, EvmStakingClient};
use gem_evm::signer::Eip1559Transaction;
use gem_evm::transaction_params::TransactionCalls;
use gem_evm::u256::u256_to_biguint;
use gem_optimism::OptimismGasOracle;
use num_bigint::BigInt;
use primitives::contract_constants::OPTIMISM_GAS_PRICE_ORACLE_CONTRACT;
use primitives::{TransactionFee, TransactionLoadInput};

use crate::contracts::IMantleGasPriceOracle;

pub struct MantleFeeCalculator<C: Client + Clone> {
    client: EthereumClient<C>,
    gas_oracle: OptimismGasOracle<C>,
}

#[async_trait]
impl<C: Client + Clone> EvmStakingClient for MantleFeeCalculator<C> {}

#[async_trait]
impl<C: Client + Clone> EvmFeeCalculator for MantleFeeCalculator<C> {
    async fn calculate_fee(&self, input: &TransactionLoadInput, calls: &TransactionCalls, gas_limit: &BigInt) -> Result<TransactionFee, Box<dyn Error + Sync + Send>> {
        let transaction_fee = preload::calculate_fee(input, calls, gas_limit)?;
        let transactions = Eip1559Transaction::from_calls(input, &transaction_fee, calls)?;
        let (l1_fees, operator_fees, token_ratio) = try_join!(
            try_join_all(transactions.iter().map(|transaction| self.gas_oracle.l1_fee(transaction.encoded_unsigned()))),
            try_join_all(transactions.iter().map(|transaction| self.operator_fee(transaction.gas_limit))),
            self.token_ratio(),
        )?;
        Ok(TransactionFee {
            fee: transaction_fee.fee + l1_fees.into_iter().sum::<BigInt>() * token_ratio + operator_fees.into_iter().sum::<BigInt>(),
            ..transaction_fee
        })
    }
}

impl<C: Client + Clone> MantleFeeCalculator<C> {
    pub fn new(client: EthereumClient<C>) -> Self {
        Self {
            gas_oracle: OptimismGasOracle::new(client.clone()),
            client,
        }
    }

    async fn token_ratio(&self) -> Result<BigInt, Box<dyn Error + Sync + Send>> {
        let ratio = self.client.call_contract(OPTIMISM_GAS_PRICE_ORACLE_CONTRACT.parse()?, IMantleGasPriceOracle::tokenRatioCall {}).await?;
        Ok(BigInt::from(u256_to_biguint(&ratio)))
    }

    async fn operator_fee(&self, gas_limit: u64) -> Result<BigInt, Box<dyn Error + Sync + Send>> {
        let fee = self
            .client
            .call_contract(OPTIMISM_GAS_PRICE_ORACLE_CONTRACT.parse()?, IMantleGasPriceOracle::getOperatorFeeCall { gasUsed: U256::from(gas_limit) })
            .await?;
        Ok(BigInt::from(u256_to_biguint(&fee)))
    }
}

#[cfg(test)]
mod tests {
    use alloy_primitives::hex::{self, encode_prefixed};
    use alloy_sol_types::SolCall;
    use gem_evm::transaction_params::transaction_calls;
    use gem_optimism::IGasPriceOracle;
    use primitives::swap::SwapData;
    use primitives::{Asset, Chain, TransactionInputType};
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn test_calculate_fee() -> Result<(), Box<dyn Error + Sync + Send>> {
        let calculator = MantleFeeCalculator::mock(|_, params| {
            let data = hex::decode(params[0]["data"].as_str().unwrap()).unwrap();
            let result = match data[..4].try_into().unwrap() {
                IGasPriceOracle::getL1FeeCall::SELECTOR => IGasPriceOracle::getL1FeeCall::abi_encode_returns(&U256::from(14_805_942_392u64)),
                IMantleGasPriceOracle::tokenRatioCall::SELECTOR => IMantleGasPriceOracle::tokenRatioCall::abi_encode_returns(&U256::from(4_182u64)),
                IMantleGasPriceOracle::getOperatorFeeCall::SELECTOR => {
                    let gas_used = IMantleGasPriceOracle::getOperatorFeeCall::abi_decode(&data).unwrap().gasUsed;
                    IMantleGasPriceOracle::getOperatorFeeCall::abi_encode_returns(&(gas_used * U256::from(10_000_000_000u64)))
                }
                selector => panic!("unexpected selector {}", encode_prefixed(selector)),
            };
            Ok(json!(encode_prefixed(result)))
        });

        let transfer = TransactionLoadInput::mock_evm(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Mantle) }, "1000000000000000000");
        let fee = calculator.calculate_fee(&transfer, &transaction_calls(&transfer)?, &BigInt::from(21_000u64)).await?;
        assert_eq!(fee.fee, BigInt::from(21_000u64 * 21_000_000_000 + 14_805_942_392 * 4_182 + 21_000 * 10_000_000_000));

        let swap = TransactionLoadInput::mock_evm(
            TransactionInputType::Swap {
                from_asset: Asset::mock_erc20(),
                to_asset: Asset::from_chain(Chain::Mantle),
                swap_data: SwapData::mock_with_data_and_approval("0x", Some("200000")),
            },
            "1000000",
        );
        let fee = calculator.calculate_fee(&swap, &transaction_calls(&swap)?, &BigInt::from(80_000u64)).await?;
        assert_eq!(fee.fee, BigInt::from(280_000u64 * 21_000_000_000 + 2 * 14_805_942_392 * 4_182 + 280_000 * 10_000_000_000));

        Ok(())
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use gem_evm::transaction_params::transaction_calls;
    use gem_jsonrpc::JsonRpcClient;
    use gem_reqwest::ReqwestClient;
    use primitives::{Asset, Chain, EVMChain, TransactionInputType};

    use super::*;

    #[tokio::test]
    async fn test_calculate_fee() -> Result<(), Box<dyn Error + Sync + Send>> {
        let settings = settings::testkit::get_test_settings();
        let client = EthereumClient::new(JsonRpcClient::new(ReqwestClient::new_test_client(settings.chains.mantle.url.clone())), EVMChain::Mantle);
        let input = TransactionLoadInput::mock_evm(TransactionInputType::Transfer { asset: Asset::from_chain(Chain::Mantle) }, "1000000000000000000");
        let calls = transaction_calls(&input)?;
        let gas_limit = BigInt::from(21_000u64);

        let fee = MantleFeeCalculator::new(client).calculate_fee(&input, &calls, &gas_limit).await?;

        assert!(fee.fee > preload::calculate_fee(&input, &calls, &gas_limit)?.fee);

        Ok(())
    }
}
