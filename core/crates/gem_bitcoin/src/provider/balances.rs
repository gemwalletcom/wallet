use async_trait::async_trait;
use chain_traits::ChainBalances;
use std::error::Error;

use gem_client::Client;
use primitives::{AssetBalance, AssetBalanceChange};

use super::balances_mapper::{map_balance_changes, map_balance_coin};
use crate::models::Address;
use crate::rpc::client::BitcoinClient;

#[async_trait]
impl<C: Client> ChainBalances for BitcoinClient<C> {
    async fn get_balance_coin(&self, address: String) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
        let address = &Address::new(&address, self.get_chain()).full();
        let account = self.get_balance(address).await?;
        Ok(map_balance_coin(&account, self.chain))
    }

    async fn get_balance_changes(&self, address: String, _limit: usize) -> Result<Vec<AssetBalanceChange>, Box<dyn Error + Send + Sync>> {
        let address = &Address::new(&address, self.get_chain()).full();
        Ok(map_balance_changes(self.get_balance_history(address).await?, self.chain))
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use crate::provider::testkit::*;
    use chain_traits::ChainBalances;
    use num_bigint::BigInt;

    #[tokio::test]
    async fn test_bitcoin_get_balance_coin() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_bitcoin_test_client();
        let address = TEST_ADDRESS.to_string();
        let balance = client.get_balance_coin(address).await?;
        assert!(balance.balance.available > num_bigint::BigUint::from(0u32));
        println!("Balance: {:?} {}", balance.balance.available, balance.asset_id);
        Ok(())
    }

    #[tokio::test]
    async fn test_bitcoin_get_balance_changes() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_bitcoin_test_client();
        let (changes, account) = tokio::try_join!(client.get_balance_changes(TEST_ADDRESS.to_string(), 10_000), client.get_balance(TEST_ADDRESS))?;

        assert_eq!(changes.into_iter().map(|change| change.value).sum::<BigInt>(), BigInt::from(account.balance));
        Ok(())
    }

    #[tokio::test]
    async fn test_bitcoin_get_balance_assets() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_bitcoin_test_client();
        let address = TEST_ADDRESS.to_string();
        let assets = client.get_balance_assets(address).await?;

        assert!(assets.is_none());
        Ok(())
    }
}
