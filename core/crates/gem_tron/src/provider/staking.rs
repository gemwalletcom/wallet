use async_trait::async_trait;
use chain_traits::ChainStaking;
use std::error::Error;

use gem_client::Client;
use primitives::{DateTime, DelegationBase, DelegationValidator};

use super::staking_mapper::{map_staking_apy, map_staking_delegations, map_staking_validators, map_witness_rewards};
use crate::rpc::TronProvider;

#[async_trait]
impl<C: Client> ChainStaking for TronProvider<C> {
    async fn get_staking_apy(&self) -> Result<Option<f64>, Box<dyn Error + Sync + Send>> {
        let (params, witnesses) = futures::try_join!(self.get_chain_parameters(), self.get_witnesses_list())?;
        Ok(Some(map_staking_apy(&map_witness_rewards(&params), &witnesses)))
    }

    async fn get_staking_validators(&self, _apy: Option<f64>) -> Result<Vec<DelegationValidator>, Box<dyn Error + Sync + Send>> {
        let (params, witnesses) = futures::try_join!(self.get_chain_parameters(), self.get_witnesses_list())?;
        Ok(map_staking_validators(witnesses, &map_witness_rewards(&params)))
    }

    async fn get_staking_delegations(&self, address: String) -> Result<Vec<DelegationBase>, Box<dyn Error + Sync + Send>> {
        let (account, reward, witnesses) = futures::try_join!(self.get_account(&address), self.get_reward(&address), self.get_witnesses_list())?;

        Ok(map_staking_delegations(account, reward, &witnesses, DateTime::now()))
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::{TEST_ADDRESS, create_test_client};
    use num_bigint::BigUint;
    use primitives::Chain;

    #[tokio::test]
    async fn test_get_staking_apy() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let apy = client.get_staking_apy().await?;
        let apy_value = apy.expect("Tron staking APY should be present");

        assert!(apy_value > 0.0 && apy_value < 50.0);
        Ok(())
    }

    #[tokio::test]
    async fn test_get_staking_validators() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let apy = client.get_staking_apy().await?;
        let validators = client.get_staking_validators(apy).await?;

        assert!(!validators.is_empty());
        assert!(validators.len() > 27);
        let system_validator = validators.iter().find(|v| v.id == "system").expect("system validator should exist");
        assert_eq!(system_validator.name, "Unstaking");
        Ok(())
    }

    #[tokio::test]
    async fn test_get_staking_delegations() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_test_client();
        let delegations = client.get_staking_delegations(TEST_ADDRESS.to_string()).await?;
        for delegation in &delegations {
            assert_eq!(delegation.asset_id.chain, Chain::Tron);
            assert!(delegation.balance >= BigUint::from(0u32));
            assert!(delegation.rewards >= BigUint::from(0u32));
            assert!(delegation.shares >= BigUint::from(0u32));
        }
        Ok(())
    }
}
