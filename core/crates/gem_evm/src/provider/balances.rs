use std::error::Error;

use alloy_primitives::Address;
use alloy_sol_types::SolCall;
#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::ChainBalances;
use futures::future::try_join_all;
use primitives::AssetBalance;

use crate::contracts::{IERC20, erc20::map_token_balances};
use crate::multicall3::{IMulticall3::Call3, MULTICALL3_CALLS_LIMIT};
use crate::provider::balances_mapper::map_balance_coin;
use crate::rpc::EthereumProvider;
use gem_client::Client;

#[cfg(feature = "rpc")]
#[async_trait]
impl<C: Client + Clone> ChainBalances for EthereumProvider<C> {
    async fn get_balance_coin(&self, address: String) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
        map_balance_coin(self.get_balance(&address).await?, self.get_chain())
    }

    async fn get_balance_tokens(&self, address: String, token_ids: Vec<String>) -> Result<Vec<AssetBalance>, Box<dyn Error + Sync + Send>> {
        let call_data = IERC20::balanceOfCall { account: address.parse()? }.abi_encode();
        let (token_ids, calls): (Vec<String>, Vec<Call3>) = token_ids
            .into_iter()
            .filter_map(|token_id| {
                let call = Call3 {
                    target: token_id.parse::<Address>().ok()?,
                    allowFailure: true,
                    callData: call_data.clone().into(),
                };
                Some((token_id, call))
            })
            .unzip();
        let results = try_join_all(calls.chunks(MULTICALL3_CALLS_LIMIT).map(|calls| self.multicall3(calls.to_vec()))).await?;
        map_token_balances(token_ids, results.into_iter().flatten().collect(), self.get_chain())
    }

    async fn get_balance_staking(&self, address: String) -> Result<Option<AssetBalance>, Box<dyn Error + Sync + Send>> {
        self.provider.get_staking_balance(&address).await
    }

    async fn get_balance_assets(&self, address: String) -> Result<Option<Vec<AssetBalance>>, Box<dyn Error + Send + Sync>> {
        self.get_asset_balances(address).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::multicall3::{IMulticall3, deployment_by_chain};
    use crate::rpc::EthereumClient;
    use crate::testkit::{TEST_ADDRESS, TOKEN_DAI_ADDRESS, TOKEN_USDC_ADDRESS};
    use alloy_primitives::{U256, hex};
    use alloy_sol_types::SolValue;
    use gem_client::ClientError;
    use gem_jsonrpc::testkit::mock_jsonrpc_client;
    use num_bigint::BigUint;
    use primitives::{AssetId, Chain, EVMChain};
    use serde_json::Value;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn test_get_balance_tokens_reads_every_token_in_one_multicall() {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = requests.clone();
        let client = mock_jsonrpc_client(move |_, params| {
            let data = hex::decode(params[0]["data"].as_str().unwrap()).unwrap();
            let calls = IMulticall3::aggregate3Call::abi_decode(&data).unwrap().calls;
            recorded.lock().unwrap().push((params[0]["to"].as_str().unwrap().to_string(), calls.len()));
            let results = calls
                .iter()
                .map(|call| {
                    let usdc = call.target == TOKEN_USDC_ADDRESS.parse::<Address>().unwrap();
                    let account = IERC20::balanceOfCall::abi_decode(&call.callData).unwrap().account;
                    assert_eq!(account, TEST_ADDRESS.parse::<Address>().unwrap());
                    IMulticall3::Result::mock(if usdc { U256::from(5).abi_encode() } else { vec![] })
                })
                .collect();
            Ok::<_, ClientError>(Value::from(hex::encode_prefixed(IMulticall3::aggregate3Call::abi_encode_returns(&results))))
        });
        let provider = EthereumProvider::new_rpc_only(EthereumClient::new(client, EVMChain::Ethereum));
        let usdc = AssetBalance::new(AssetId::from(Chain::Ethereum, Some(TOKEN_USDC_ADDRESS.to_string())), BigUint::from(5u32));
        let token_ids = vec![TOKEN_USDC_ADDRESS.to_string(), "invalid".to_string(), TOKEN_DAI_ADDRESS.to_string()];

        assert_eq!(provider.get_balance_tokens(TEST_ADDRESS.to_string(), token_ids).await.unwrap(), vec![usdc.clone()]);
        assert_eq!(*requests.lock().unwrap(), vec![(deployment_by_chain(&EVMChain::Ethereum).to_string(), 2)]);

        let over_limit = vec![TOKEN_USDC_ADDRESS.to_string(); MULTICALL3_CALLS_LIMIT + 1];
        assert_eq!(provider.get_balance_tokens(TEST_ADDRESS.to_string(), over_limit).await.unwrap().len(), MULTICALL3_CALLS_LIMIT + 1);
        assert_eq!(requests.lock().unwrap().iter().map(|(_, calls)| *calls).collect::<Vec<_>>(), vec![2, MULTICALL3_CALLS_LIMIT, 1]);

        assert!(provider.get_balance_tokens(TEST_ADDRESS.to_string(), vec![TOKEN_DAI_ADDRESS.to_string()]).await.is_err());
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::{TEST_ADDRESS, TOKEN_DAI_ADDRESS, TOKEN_USDC_ADDRESS, create_arbitrum_test_client, create_ethereum_test_client, create_smartchain_test_client};
    use chain_traits::ChainBalances;
    use num_bigint::BigUint;
    use primitives::{AssetId, Chain};

    #[tokio::test]
    async fn test_ethereum_get_balance_coin() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ethereum_test_client();
        let balance = client.get_balance_coin(TEST_ADDRESS.to_string()).await?;

        println!("Ethereum ETH Balance: {:?}", balance.balance.available);

        assert_eq!(balance.asset_id.chain, Chain::Ethereum);
        assert!(balance.balance.available > num_bigint::BigUint::from(0u32));

        Ok(())
    }

    #[tokio::test]
    async fn test_arbitrum_get_balance_coin() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_arbitrum_test_client();
        let balance = client.get_balance_coin(TEST_ADDRESS.to_string()).await?;

        println!("Arbitrum ETH Balance: {:?}", balance.balance.available);

        assert_eq!(balance.asset_id.chain, Chain::Arbitrum);
        assert!(balance.balance.available > num_bigint::BigUint::from(0u32));

        Ok(())
    }

    #[tokio::test]
    async fn test_smartchain_get_balance_coin() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_smartchain_test_client();
        let balance = client.get_balance_coin(TEST_ADDRESS.to_string()).await?;

        println!("Smartchain BNB Balance: {:?}", balance.balance.available);

        assert_eq!(balance.asset_id.chain, Chain::SmartChain);
        assert!(balance.balance.available > BigUint::from(0u32));

        Ok(())
    }

    #[tokio::test]
    async fn test_ethereum_get_balance_tokens() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_ethereum_test_client();
        let token_ids = vec![TOKEN_USDC_ADDRESS.to_string(), TOKEN_DAI_ADDRESS.to_string()];

        let balances = client.get_balance_tokens(TEST_ADDRESS.to_string(), token_ids.clone()).await?;

        assert_eq!(
            balances.into_iter().map(|balance| balance.asset_id).collect::<Vec<_>>(),
            token_ids.into_iter().map(|token_id| AssetId::from(Chain::Ethereum, Some(token_id))).collect::<Vec<_>>()
        );

        Ok(())
    }
}
