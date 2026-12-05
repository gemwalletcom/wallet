use std::{error::Error, iter};

#[cfg(feature = "rpc")]
use async_trait::async_trait;
#[cfg(feature = "rpc")]
use chain_traits::ChainStaking;
use futures::future::try_join_all;
use primitives::{DelegationBase, DelegationValidator};

use crate::models::staking::{SuiStakeDelegation, SuiValidators};
use crate::provider::staking_mapper::{self, map_apy_epochs, map_rewards, map_stake_delegations, map_staked_sui, map_system_state, map_validator_addresses, map_validator_apys};
use crate::rpc::SuiProvider;
use crate::rpc::mapper::map_epoch;
use crate::rpc::proto::FieldMask;

const STAKING_APY_READ_MASK: &[&str] = &[
    "epoch",
    "system_state.parameters.stake_subsidy_start_epoch",
    "system_state.validators.active_validators.address",
    "system_state.validators.active_validators.staking_pool.id",
    "system_state.validators.active_validators.staking_pool.sui_balance",
    "system_state.validators.active_validators.staking_pool.pool_token_balance",
];
const SYSTEM_STATE_READ_MASK: &[&str] = &["epoch", "start", "system_state.parameters.epoch_duration_ms"];

#[cfg(feature = "rpc")]
#[async_trait]
impl ChainStaking for SuiProvider {
    async fn get_staking_apy(&self) -> Result<Option<f64>, Box<dyn Error + Sync + Send>> {
        let validators = self.get_validator_apys().await?;
        let apy = staking_mapper::map_staking_apy(validators)?;
        Ok(Some(apy))
    }

    async fn get_staking_validators(&self, _apy: Option<f64>) -> Result<Vec<DelegationValidator>, Box<dyn Error + Sync + Send>> {
        let validators = self.get_validator_apys().await?;
        let delegation_validators = staking_mapper::map_validators(validators);
        Ok(delegation_validators)
    }

    async fn get_staking_delegations(&self, address: String) -> Result<Vec<DelegationBase>, Box<dyn Error + Sync + Send>> {
        let (delegations, epoch) = futures::try_join!(self.get_stake_delegations(address), self.get_epoch(None, Some(FieldMask::from_paths(SYSTEM_STATE_READ_MASK))))?;
        let delegation_bases = staking_mapper::map_delegations(delegations, &map_system_state(epoch)?);
        Ok(delegation_bases)
    }
}

impl SuiProvider {
    pub(crate) async fn get_stake_delegations(&self, address: String) -> Result<Vec<SuiStakeDelegation>, Box<dyn Error + Send + Sync>> {
        let staked_sui = map_staked_sui(self.list_staked_sui(&address).await?)?;
        if staked_sui.is_empty() {
            return Ok(Vec::new());
        }
        let ids = staked_sui.iter().map(|stake| stake.id).collect::<Vec<_>>();
        let pool_ids = staked_sui.iter().map(|stake| stake.pool_id).collect::<Vec<_>>();
        let (rewards, validator_addresses) = futures::try_join!(self.simulate_rewards(&ids), self.simulate_validator_addresses(&pool_ids))?;

        Ok(map_stake_delegations(staked_sui, map_rewards(rewards, ids.len())?, map_validator_addresses(validator_addresses, pool_ids.len())?))
    }

    async fn get_validator_apys(&self) -> Result<SuiValidators, Box<dyn Error + Send + Sync>> {
        let read_mask = FieldMask::from_paths(STAKING_APY_READ_MASK);
        let latest_epoch = map_epoch(self.get_epoch(None, Some(read_mask.clone())).await?)?;
        let previous_epochs = try_join_all(map_apy_epochs(&latest_epoch).rev().map(|epoch| self.get_epoch(Some(epoch), Some(read_mask.clone())))).await?;
        let epochs = iter::once(Ok(latest_epoch)).chain(previous_epochs.into_iter().map(map_epoch)).collect::<Result<Vec<_>, _>>()?;

        map_validator_apys(&epochs)
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::provider::testkit::*;

    #[tokio::test]
    async fn test_get_staking_apy() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let apy = client.get_staking_apy().await?;
        assert!(apy.is_some());
        println!("Staking APY: {:?}", apy);
        Ok(())
    }

    #[tokio::test]
    async fn test_get_staking_validators() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_sui_test_client();
        let validators = client.get_staking_validators(Some(5.0)).await?;
        assert!(!validators.is_empty());
        println!("Found {} validators", validators.len());
        Ok(())
    }
}
