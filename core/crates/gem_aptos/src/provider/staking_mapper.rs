use std::error::Error;

use num_bigint::BigUint;
use primitives::{Chain, DateTime, DelegationBase, DelegationState, DelegationValidator};

use crate::models::{DelegationPoolStake, RewardRate, ValidatorInfo, ValidatorSet};

pub fn map_validators(validator_set: ValidatorSet, apy: f64, pool_address: &str, commission: f64) -> Vec<DelegationValidator> {
    validator_set.active_validators.iter().filter(|v| v.addr == pool_address).map(|v| map_validator(v, apy, commission, true)).collect()
}

pub fn map_validator(validator: &ValidatorInfo, apy: f64, commission: f64, is_active: bool) -> DelegationValidator {
    DelegationValidator::stake(Chain::Aptos, validator.addr.clone(), String::new(), is_active, commission, apy - (apy * commission / 100.0))
}

fn map_delegation(asset_id: &primitives::AssetId, state: DelegationState, balance: BigUint, validator_id: &str, completion_date: Option<DateTime>) -> DelegationBase {
    DelegationBase {
        asset_id: asset_id.clone(),
        state,
        balance,
        shares: BigUint::from(0u32),
        rewards: BigUint::from(0u32),
        completion_date,
        delegation_id: format!("{}_{}", state.as_ref().to_lowercase(), validator_id),
        validator_id: validator_id.to_string(),
    }
}

pub fn map_delegations(stakes: Vec<(String, DelegationPoolStake)>, lockup_secs: u64) -> Vec<DelegationBase> {
    let asset_id = Chain::Aptos.as_asset_id();
    let withdrawal_completion = Some(DateTime::from_timestamp(lockup_secs as i64));

    stakes
        .into_iter()
        .flat_map(|(pool_address, stake)| {
            let mut delegations = Vec::new();

            if stake.active > BigUint::from(0u32) {
                delegations.push(map_delegation(&asset_id, DelegationState::Active, stake.active, &pool_address, None));
            }

            if stake.pending_inactive > BigUint::from(0u32) {
                delegations.push(map_delegation(&asset_id, DelegationState::Deactivating, stake.pending_inactive, &pool_address, withdrawal_completion));
            }

            if stake.inactive > BigUint::from(0u32) {
                delegations.push(map_delegation(&asset_id, DelegationState::AwaitingWithdrawal, stake.inactive, &pool_address, None));
            }

            delegations
        })
        .collect()
}

pub fn map_commission_percentage(values: &[String]) -> f64 {
    let commission_bps = values.first().and_then(|value| value.parse::<u64>().ok()).unwrap_or(0);
    commission_bps as f64 / 100.0
}

pub fn map_lockup_secs(values: &[String]) -> Result<u64, Box<dyn Error + Sync + Send>> {
    Ok(values.first().and_then(|value| value.parse::<u64>().ok()).ok_or("Failed to parse lockup_secs")?)
}

pub fn calculate_apy(reward_rate: &RewardRate) -> f64 {
    if reward_rate.denominator == 0 {
        return 0.0;
    }

    let epoch_rewards_rate = reward_rate.numerator as f64 / reward_rate.denominator as f64;
    let epochs_per_year = 365.25 * 24.0 * 60.0 * 60.0 / 7200.0;

    epoch_rewards_rate * epochs_per_year * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::KNOWN_VALIDATOR_POOL;

    const LOCKUP_SECS: u64 = 1700000000;

    #[test]
    fn test_map_validators() {
        assert_eq!(
            map_validators(ValidatorSet::mock(), 10.0, KNOWN_VALIDATOR_POOL, 10.0),
            vec![DelegationValidator::stake(Chain::Aptos, KNOWN_VALIDATOR_POOL.to_string(), String::new(), true, 10.0, 9.0)]
        );
    }

    #[test]
    fn test_map_commission_percentage() {
        assert_eq!(map_commission_percentage(&["1050".to_string()]), 10.5);
        assert_eq!(map_commission_percentage(&["invalid".to_string()]), 0.0);
        assert_eq!(map_commission_percentage(&[]), 0.0);
    }

    #[test]
    fn test_map_lockup_secs() {
        assert_eq!(map_lockup_secs(&[LOCKUP_SECS.to_string()]).unwrap(), LOCKUP_SECS);
        assert_eq!(map_lockup_secs(&["invalid".to_string()]).unwrap_err().to_string(), "Failed to parse lockup_secs");
        assert_eq!(map_lockup_secs(&[]).unwrap_err().to_string(), "Failed to parse lockup_secs");
    }

    #[test]
    fn test_calculate_apy() {
        let reward_rate = RewardRate {
            numerator: 1600000000000,
            denominator: 100000000000000000,
        };

        assert!((calculate_apy(&reward_rate) - 7.0128).abs() < 0.01);
    }

    #[test]
    fn test_calculate_apy_zero_denominator() {
        let reward_rate = RewardRate { numerator: 1600000000000000, denominator: 0 };

        assert_eq!(calculate_apy(&reward_rate), 0.0);
    }

    #[test]
    fn test_map_delegations_active() {
        let delegations = map_delegations(vec![("pool".to_string(), DelegationPoolStake::mock(1000, 0, 0))], LOCKUP_SECS);

        assert_eq!(delegations.len(), 1);
        assert_eq!(delegations[0].state, DelegationState::Active);
        assert_eq!(delegations[0].balance, BigUint::from(1000u32));
        assert!(delegations[0].completion_date.is_none());
    }

    #[test]
    fn test_map_delegations_pending_inactive() {
        let delegations = map_delegations(vec![("pool".to_string(), DelegationPoolStake::mock(0, 0, 300))], LOCKUP_SECS);

        assert_eq!(delegations.len(), 1);
        assert_eq!(delegations[0].state, DelegationState::Deactivating);
        assert_eq!(delegations[0].balance, BigUint::from(300u32));
        assert!(delegations[0].completion_date.is_some());
    }

    #[test]
    fn test_map_delegations_inactive() {
        let delegations = map_delegations(vec![("pool".to_string(), DelegationPoolStake::mock(0, 200, 0))], LOCKUP_SECS);

        assert_eq!(delegations.len(), 1);
        assert_eq!(delegations[0].state, DelegationState::AwaitingWithdrawal);
        assert_eq!(delegations[0].balance, BigUint::from(200u32));
        assert!(delegations[0].completion_date.is_none());
    }

    #[test]
    fn test_map_delegations_multiple_states() {
        let delegations = map_delegations(vec![("pool".to_string(), DelegationPoolStake::mock(1000, 200, 300))], LOCKUP_SECS);

        assert_eq!(delegations.len(), 3);
    }
}
