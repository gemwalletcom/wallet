use async_trait::async_trait;
use chain_traits::ChainBalances;
use futures::try_join;
use std::error::Error;

use gem_client::Client;
use primitives::{Asset, AssetBalance, AssetId};

use super::balances_mapper::{map_balance_assets, map_balance_staking, map_balance_token, map_balance_tokens};
use super::preload_cache::HyperCoreCache;
use crate::rpc::client::HyperCoreClient;

const NATIVE_TOKEN_INDEX: u32 = 150;

#[async_trait]
impl<C: Client> ChainBalances for HyperCoreClient<C> {
    async fn get_balance_coin(&self, address: String) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
        let balances = self.get_spot_balances(&address).await?;
        let native_decimals = Asset::from_chain(self.chain).decimals;
        let Some(balance) = balances.balances.iter().find(|balance| balance.token == NATIVE_TOKEN_INDEX) else {
            return Ok(AssetBalance::new_zero_balance(self.chain.as_asset_id()));
        };

        map_balance_token(self.chain.as_asset_id(), balance, balances.available_after_maintenance(balance.token), native_decimals)
    }

    async fn get_balance_tokens(&self, address: String, token_ids: Vec<String>) -> Result<Vec<AssetBalance>, Box<dyn Error + Sync + Send>> {
        let indexes: Vec<i32> = token_ids.iter().filter_map(|token_id| AssetId::from(self.chain, Some(token_id.clone())).token_components()?.2).collect();
        let cache = HyperCoreCache::new(self.preferences.clone(), self.config.clone());
        let (spot_balances, spot_tokens) = try_join!(self.get_spot_balances(&address), cache.get_spot_tokens(&indexes, self.get_spot_meta()))?;
        Ok(map_balance_tokens(&spot_balances, &spot_tokens, &token_ids, self.chain))
    }

    async fn get_balance_staking(&self, address: String) -> Result<Option<AssetBalance>, Box<dyn Error + Sync + Send>> {
        let balance = self.get_stake_balance(&address).await?;
        Ok(Some(map_balance_staking(&balance, self.chain)?))
    }

    async fn get_balance_assets(&self, address: String) -> Result<Option<Vec<AssetBalance>>, Box<dyn Error + Send + Sync>> {
        let spot_balances = self.get_spot_balances(&address).await?;
        let indexes: Vec<i32> = spot_balances.balances.iter().map(|balance| balance.token as i32).collect();
        let cache = HyperCoreCache::new(self.preferences.clone(), self.config.clone());
        let spot_tokens = cache.get_spot_tokens(&indexes, self.get_spot_meta()).await?;
        Ok(Some(map_balance_assets(&spot_balances, &spot_tokens, self.chain)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use chain_traits::ChainBalances;
    use primitives::Chain;
    use primitives::asset_constants::HYPERCORE_SPOT_USDC_TOKEN_ID;
    use serde_json::json;

    use crate::models::balance::Balances;
    use crate::models::spot::SpotMeta;
    use crate::provider::balances_mapper::{map_balance_assets, map_balance_tokens};
    use crate::rpc::client::HyperCoreClient;

    #[tokio::test]
    async fn test_balances_get_spot_meta_only_for_new_tokens() {
        let balances_response = include_bytes!("../../testdata/perpetual_balance_response_spot_clearinghouse_state.json");
        let spot_meta_response = include_bytes!("../../testdata/spot_meta_spot_swap.json");
        let seen_requests = Arc::new(Mutex::new(Vec::new()));
        let client = HyperCoreClient::mock_with_responses_by_request(
            vec![
                (json!({"type": "spotClearinghouseState", "user": "0x123"}), balances_response.to_vec()),
                (json!({"type": "spotClearinghouseState", "user": "0x456"}), br#"{"balances": [], "tokenToAvailableAfterMaintenance": []}"#.to_vec()),
                (json!({"type": "spotMeta"}), spot_meta_response.to_vec()),
            ],
            Arc::clone(&seen_requests),
        );
        let spot_meta_requests = || seen_requests.lock().unwrap().iter().filter(|request| request["type"] == "spotMeta").count();
        let balances: Balances = serde_json::from_slice(balances_response).unwrap();
        let spot_meta: SpotMeta = serde_json::from_slice(spot_meta_response).unwrap();
        let usdc = HYPERCORE_SPOT_USDC_TOKEN_ID.to_string();
        let token_ids = vec![usdc.clone(), spot_meta.tokens[1].asset_id(Chain::HyperCore).token_id.unwrap()];

        assert_eq!(client.get_balance_assets("0x456".to_string()).await.unwrap(), Some(vec![]));
        assert_eq!(spot_meta_requests(), 0);

        assert_eq!(client.get_balance_assets("0x123".to_string()).await.unwrap(), Some(map_balance_assets(&balances, &spot_meta.tokens, Chain::HyperCore)));
        assert_eq!(spot_meta_requests(), 1);

        assert_eq!(
            client.get_balance_tokens("0x123".to_string(), vec![usdc.clone()]).await.unwrap(),
            map_balance_tokens(&balances, &spot_meta.tokens, &[usdc], Chain::HyperCore)
        );
        assert_eq!(spot_meta_requests(), 1);

        assert_eq!(
            client.get_balance_tokens("0x123".to_string(), token_ids.clone()).await.unwrap(),
            map_balance_tokens(&balances, &spot_meta.tokens, &token_ids, Chain::HyperCore)
        );
        assert_eq!(spot_meta_requests(), 2);

        assert_eq!(
            client.get_balance_tokens("0x123".to_string(), token_ids.clone()).await.unwrap(),
            map_balance_tokens(&balances, &spot_meta.tokens, &token_ids, Chain::HyperCore)
        );
        assert_eq!(spot_meta_requests(), 2);
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::{TEST_ADDRESS, USDC_TOKEN_ID, create_hypercore_test_client};
    use chain_traits::ChainBalances;
    use num_bigint::BigUint;

    #[tokio::test]
    async fn test_hypercore_get_balance_coin() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_hypercore_test_client();
        let address = TEST_ADDRESS.to_string();
        let balance = client.get_balance_coin(address).await?;

        println!("Hypercore coin balance: {:?} {}", balance.balance.available, balance.asset_id);

        assert!(balance.balance.available >= BigUint::from(0u64));
        assert_eq!(balance.asset_id.chain, primitives::Chain::HyperCore);
        Ok(())
    }

    #[tokio::test]
    async fn test_hypercore_get_balance_tokens() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_hypercore_test_client();
        let address = TEST_ADDRESS.to_string();
        let token_balances = client.get_balance_tokens(address, vec![USDC_TOKEN_ID.to_string()]).await?;

        println!("Hypercore token balances: {:?}", token_balances);

        assert!(!token_balances.is_empty());
        assert_eq!(token_balances[0].asset_id.chain, primitives::Chain::HyperCore);
        Ok(())
    }

    #[tokio::test]
    async fn test_hypercore_get_balance_staking() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_hypercore_test_client();
        let address = TEST_ADDRESS.to_string();
        let balance = client.get_balance_staking(address).await?.ok_or("not found")?;

        println!("Hypercore staking balance: {:?}", balance.balance.staked);

        assert!(balance.balance.staked >= BigUint::from(0u64));
        assert_eq!(balance.asset_id.chain, primitives::Chain::HyperCore);
        Ok(())
    }

    #[tokio::test]
    async fn test_hypercore_get_balance_assets() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_hypercore_test_client();
        let address = TEST_ADDRESS.to_string();
        let assets = client.get_balance_assets(address).await?.unwrap();

        println!("Hypercore asset balances: {:?}", assets);

        for asset in &assets {
            assert_eq!(asset.asset_id.chain, primitives::Chain::HyperCore);
            assert!(asset.asset_id.token_id.is_some());
        }
        Ok(())
    }
}
