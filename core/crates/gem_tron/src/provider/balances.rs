use alloy_sol_types::SolCall;
use async_trait::async_trait;
use chain_traits::ChainBalances;
use futures::future::try_join_all;
use gem_evm::{contracts::IERC20, multicall3::IMulticall3};
use std::error::Error;

use gem_client::Client;
use num_bigint::BigUint;
use primitives::{AssetBalance, AssetId, Chain, asset_balance::BalanceMetadata};

use crate::{
    address::TronAddress,
    provider::balances_mapper::{map_balance_staking, map_coin_balance, map_token_balances},
    rpc::{
        TronAccountProvider, TronProvider,
        constants::{MULTICALL3_CALLS_LIMIT, MULTICALL3_CONTRACT},
        trongrid::{client::TronGridClient, mapper::TronGridMapper, model::TronGridAccount},
    },
};

#[async_trait]
impl<C: Client> ChainBalances for TronProvider<C> {
    async fn get_balance_coin(&self, address: String) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
        let account = self.get_account(&address).await?;
        map_coin_balance(&account)
    }

    async fn get_balance_tokens(&self, address: String, token_ids: Vec<String>) -> Result<Vec<AssetBalance>, Box<dyn Error + Sync + Send>> {
        let call_data = IERC20::balanceOfCall {
            account: TronAddress::parse(&address)?.into(),
        }
        .abi_encode();
        let (token_ids, calls): (Vec<String>, Vec<IMulticall3::Call3>) = token_ids
            .into_iter()
            .filter_map(|token_id| {
                let call = IMulticall3::Call3 {
                    target: TronAddress::parse(&token_id).ok()?.into(),
                    allowFailure: true,
                    callData: call_data.clone().into(),
                };
                Some((token_id, call))
            })
            .unzip();
        let results = try_join_all(
            calls
                .chunks(MULTICALL3_CALLS_LIMIT)
                .map(|calls| async move { self.call_contract(MULTICALL3_CONTRACT, &IMulticall3::aggregate3Call { calls: calls.to_vec() }).await }),
        )
        .await?;
        map_token_balances(token_ids, results.into_iter().flatten().collect())
    }

    async fn get_balance_staking(&self, address: String) -> Result<Option<AssetBalance>, Box<dyn Error + Sync + Send>> {
        let account = self.get_account(&address).await?;
        if account.is_new() {
            return Ok(Some(AssetBalance::new_staking_with_metadata(
                AssetId::from_chain(Chain::Tron),
                BigUint::from(0u32),
                BigUint::from(0u32),
                BigUint::from(0u32),
                BalanceMetadata::default(),
            )));
        }
        let (reward, usage) = futures::try_join!(self.get_reward(&address), self.get_account_usage(&address))?;
        Ok(Some(map_balance_staking(&account, &reward, &usage)?))
    }

    async fn get_balance_assets(&self, address: String) -> Result<Option<Vec<AssetBalance>>, Box<dyn Error + Send + Sync>> {
        Ok(Some(self.get_indexer_accounts(&address).await?.into_iter().next().map(TronGridMapper::map_asset_balances).unwrap_or_default()))
    }
}

#[async_trait]
impl<C: Client> TronAccountProvider for TronGridClient<C> {
    async fn get_accounts_by_address(&self, address: &str) -> Result<Vec<TronGridAccount>, Box<dyn Error + Send + Sync>> {
        Ok(self.get_accounts(address).await?.data)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::TronClient;
    use gem_client::testkit::MockClient;
    use primitives::asset_constants::TRON_USDT_TOKEN_ID;
    use std::sync::{Arc, Mutex};

    #[tokio::test]
    async fn test_get_balance_tokens_reads_every_token_in_one_multicall() {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = requests.clone();
        let client = MockClient::new().with_post(move |_, body| {
            recorded.lock().unwrap().push(String::from_utf8_lossy(body).to_string());
            Ok(include_bytes!("../../testdata/trigger_constant_contract_multicall_balances.json").to_vec())
        });
        let provider = TronProvider::new_rpc_only(TronClient::new(client));
        let token_ids = vec![
            TRON_USDT_TOKEN_ID.to_string(),
            "TKzxdSv2FZKQrEqkKVgp5DcwEXBEKMg2Ax".to_string(),
            "invalid".to_string(),
            "TWd4WrZ9wn84f5x1hZhL4DHvk738ns5jwb".to_string(),
        ];

        let balances = provider.get_balance_tokens("TWd4WrZ9wn84f5x1hZhL4DHvk738ns5jwb".to_string(), token_ids).await.unwrap();

        assert_eq!(balances, vec![AssetBalance::new(AssetId::from(Chain::Tron, Some(TRON_USDT_TOKEN_ID.to_string())), BigUint::from(310269833002037_u64))]);
        let requests = requests.lock().unwrap();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].contains(MULTICALL3_CONTRACT));
    }

    #[tokio::test]
    async fn test_get_balance_staking_new_account() {
        let (provider, requests) = TronProvider::mock_staking("{}", r#"{"reward": 0}"#, "{}");

        let balance = provider.get_balance_staking("TWyfeETbW7FToY5YdiYCMLpZSS1oCsNE8h".to_string()).await.unwrap().unwrap();

        assert_eq!(
            balance,
            AssetBalance::new_staking_with_metadata(AssetId::from_chain(Chain::Tron), BigUint::from(0u32), BigUint::from(0u32), BigUint::from(0u32), BalanceMetadata::default())
        );
        assert_eq!(*requests.lock().unwrap(), vec!["/wallet/getaccount"]);
    }

    #[tokio::test]
    async fn test_get_balance_staking_with_votes() {
        let (provider, _) = TronProvider::mock_staking(include_str!("../../testdata/balance_coin.json"), r#"{"reward": 17167235}"#, include_str!("../../testdata/account_resource.json"));

        let balance = provider.get_balance_staking("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()).await.unwrap().unwrap();

        assert_eq!(balance.balance.rewards, BigUint::from(17167235u32));
        assert_eq!(
            balance.balance.metadata,
            Some(BalanceMetadata {
                votes: 650,
                energy_available: 14101,
                energy_total: 14101,
                bandwidth_available: 4147,
                bandwidth_total: 4147,
            })
        );
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, TEST_USDT_TOKEN_ID, create_test_client};
    use num_bigint::BigUint;
    use primitives::Chain;

    #[tokio::test]
    async fn test_tron_get_balance_coin() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let balance = client.get_balance_coin(TEST_ADDRESS.to_string()).await?;

        assert_eq!(balance.asset_id.chain, Chain::Tron);
        assert_eq!(balance.asset_id.token_id, None);
        assert!(balance.balance.available > BigUint::from(0u32));

        Ok(())
    }

    #[tokio::test]
    async fn test_get_balance_tokens() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let token_ids = vec![TEST_USDT_TOKEN_ID.to_string()];

        let balances = client.get_balance_tokens(TEST_ADDRESS.to_string(), token_ids.clone()).await?;

        assert_eq!(balances.len(), token_ids.len());
        for (i, balance) in balances.iter().enumerate() {
            assert_eq!(balance.asset_id.chain, Chain::Tron);
            assert_eq!(balance.asset_id.token_id, Some(token_ids[i].clone()));
            assert!(balance.balance.available > BigUint::from(0u32));
        }

        assert!(balances.first().unwrap().balance.available > BigUint::from(0u32), "USDT balance should be greater than 0");

        Ok(())
    }

    #[tokio::test]
    async fn test_get_balance_staking() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let balance = client.get_balance_staking(TEST_ADDRESS.to_string()).await?;

        let balance = balance.ok_or("Staking balance not found")?;

        assert_eq!(balance.asset_id.chain, Chain::Tron);
        assert_eq!(balance.asset_id.token_id, None);
        assert!(balance.balance.staked > BigUint::from(0u32));

        let metadata = balance.balance.metadata.as_ref().ok_or("Metadata not found")?;

        assert!(metadata.bandwidth_available > 0);
        assert!(metadata.bandwidth_total >= 600);

        assert!(metadata.bandwidth_available <= metadata.bandwidth_total);
        assert!(metadata.energy_available <= metadata.energy_total);

        Ok(())
    }

    #[tokio::test]
    async fn test_tron_get_balance_assets() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let address = TEST_ADDRESS.to_string();
        let assets = client.get_balance_assets(address).await?.unwrap();

        assert!(!assets.is_empty(), "TRON test address should have TRC20 tokens");

        for asset in &assets {
            assert_eq!(asset.asset_id.chain, Chain::Tron);
            assert!(asset.balance.available > BigUint::from(0u32));
            assert!(asset.asset_id.token_id.is_some());
        }
        Ok(())
    }
}
