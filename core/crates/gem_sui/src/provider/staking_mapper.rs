use std::{error::Error, ops::Range};

use num_bigint::BigUint;
use primitives::{Chain, DateTime, DelegationBase, DelegationState, DelegationValidator};

use crate::models::staking::{StakedSuiObject, SuiStake, SuiStakeDelegation, SuiSystemState, SuiValidator, SuiValidators};
use crate::rpc::mapper::map_epoch;
use crate::rpc::proto::{self, ExecutedTransaction, GetEpochResponse, SimulateTransactionResponse, Timestamp};
use crate::types::Address;

const STAKING_APY_EPOCH_COUNT: u64 = 5;

pub fn map_validators(validators: SuiValidators) -> Vec<DelegationValidator> {
    validators
        .apys
        .into_iter()
        .map(|validator| DelegationValidator::stake(Chain::Sui, validator.address, String::new(), true, 0.0, validator.apy * 100.0))
        .collect()
}

pub fn map_delegations(delegations: Vec<SuiStakeDelegation>, system_state: &SuiSystemState) -> Vec<DelegationBase> {
    delegations
        .into_iter()
        .flat_map(|delegation| {
            let validator_address = delegation.validator_address.clone();
            delegation.stakes.into_iter().map(move |stake| {
                let (state, completion_date) = if stake.stake_active_epoch > system_state.epoch {
                    (DelegationState::Activating, activation_date(stake.stake_active_epoch, system_state))
                } else {
                    (DelegationState::Active, None)
                };

                DelegationBase {
                    asset_id: Chain::Sui.as_asset_id(),
                    state,
                    balance: stake.principal,
                    shares: BigUint::from(0u32),
                    rewards: stake.estimated_reward.unwrap_or_else(|| BigUint::from(0u32)),
                    completion_date,
                    delegation_id: stake.staked_sui_id,
                    validator_id: validator_address.clone(),
                }
            })
        })
        .collect()
}

pub fn map_staking_apy(validators: SuiValidators) -> Result<f64, Box<dyn std::error::Error + Send + Sync>> {
    let max_apy = validators.apys.into_iter().map(|v| v.apy).fold(0.0, f64::max);
    Ok(max_apy * 100.0)
}

pub(crate) fn map_staked_sui(objects: Vec<proto::Object>) -> Result<Vec<StakedSuiObject>, Box<dyn Error + Send + Sync>> {
    objects
        .into_iter()
        .map(|object| object.contents.ok_or("missing Sui staked object contents")?.deserialize::<StakedSuiObject>().map_err(Into::into))
        .collect()
}

pub(crate) fn map_rewards(response: SimulateTransactionResponse, staked_sui_count: usize) -> Result<Vec<u64>, Box<dyn Error + Send + Sync>> {
    map_return_values(response, staked_sui_count, "rewards", "u64", size_of::<u64>())?
        .into_iter()
        .map(|value| Ok(u64::from_le_bytes(value.as_slice().try_into()?)))
        .collect()
}

pub(crate) fn map_validator_addresses(response: SimulateTransactionResponse, pool_count: usize) -> Result<Vec<Address>, Box<dyn Error + Send + Sync>> {
    map_return_values(response, pool_count, "validator address", "address", Address::LENGTH)?
        .into_iter()
        .map(|value| Ok(Address::from_bytes(&value)?))
        .collect()
}

fn map_return_values(response: SimulateTransactionResponse, count: usize, label: &str, type_name: &str, length: usize) -> Result<Vec<Vec<u8>>, Box<dyn Error + Send + Sync>> {
    if !response.transaction.as_ref().is_some_and(ExecutedTransaction::execution_success) {
        return Err("Sui staking transaction simulation failed".into());
    }
    if count != response.command_outputs.len() {
        return Err(format!("missing Sui {label} command outputs").into());
    }

    response
        .command_outputs
        .into_iter()
        .map(|output| {
            let value = output.return_values.into_iter().next().and_then(|value| value.value).ok_or_else(|| format!("missing Sui {label} BCS value"))?;
            match value.value {
                Some(bytes) if value.name.as_deref() == Some(type_name) && bytes.len() == length => Ok(bytes),
                _ => Err(format!("invalid Sui {label} BCS value").into()),
            }
        })
        .collect()
}

pub(crate) fn map_stake_delegations(staked_sui: Vec<StakedSuiObject>, rewards: Vec<u64>, validator_addresses: Vec<Address>) -> Vec<SuiStakeDelegation> {
    staked_sui
        .into_iter()
        .zip(rewards)
        .zip(validator_addresses)
        .map(|((stake, rewards), validator_address)| SuiStakeDelegation {
            validator_address: validator_address.to_string(),
            staking_pool: stake.pool_id.to_string(),
            stakes: vec![SuiStake {
                staked_sui_id: stake.id.to_string(),
                principal: BigUint::from(stake.principal),
                stake_active_epoch: stake.stake_activation_epoch,
                estimated_reward: Some(BigUint::from(rewards)),
            }],
        })
        .collect()
}

pub(crate) fn map_system_state(response: GetEpochResponse) -> Result<SuiSystemState, Box<dyn Error + Send + Sync>> {
    let epoch = map_epoch(response)?;
    Ok(SuiSystemState {
        epoch: epoch.epoch,
        epoch_start_ms: epoch.start.as_ref().map(Timestamp::millis),
        epoch_duration_ms: epoch.system_state.and_then(|state| state.parameters).and_then(|parameters| parameters.epoch_duration_ms),
    })
}

pub(crate) fn map_apy_epochs(latest_epoch: &proto::Epoch) -> Range<u64> {
    let stake_subsidy_start_epoch = latest_epoch
        .system_state
        .as_ref()
        .and_then(|state| state.parameters.as_ref())
        .and_then(|parameters| parameters.stake_subsidy_start_epoch)
        .unwrap_or_default();

    latest_epoch.epoch.saturating_sub(STAKING_APY_EPOCH_COUNT - 1).max(stake_subsidy_start_epoch)..latest_epoch.epoch
}

pub(crate) fn map_validator_apys(epochs: &[proto::Epoch]) -> Result<SuiValidators, Box<dyn Error + Send + Sync>> {
    let latest_validators = epochs.first().ok_or("missing Sui epoch")?.system_state.as_ref().and_then(|state| state.validators.as_ref()).ok_or("missing Sui validators")?;

    let apys = latest_validators
        .active_validators
        .iter()
        .filter_map(|validator| {
            let address = validator.address.clone()?;
            let pool_id = validator.staking_pool.as_ref()?.id.as_deref()?;
            let (total_apy, count) = epochs
                .windows(2)
                .filter_map(|window| {
                    let current_rate = validator_pool_rate(&window[0], pool_id)?;
                    let previous_rate = validator_pool_rate(&window[1], pool_id)?;
                    let apy = if current_rate > 0.0 { (previous_rate / current_rate).powf(365.0) - 1.0 } else { 0.0 };
                    (apy.is_finite() && apy > 0.0 && apy < 0.1).then_some(apy)
                })
                .fold((0.0, 0), |(total, count), apy| (total + apy, count + 1));

            let apy = if count == 0 { 0.0 } else { total_apy / count as f64 };
            Some(SuiValidator { address, apy })
        })
        .collect();

    Ok(SuiValidators { apys })
}

fn validator_pool_rate(epoch: &proto::Epoch, pool_id: &str) -> Option<f64> {
    let pool = epoch.system_state.as_ref()?.validators.as_ref()?.active_validators.iter().find_map(|validator| {
        let pool = validator.staking_pool.as_ref()?;
        (pool.id.as_deref() == Some(pool_id)).then_some(pool)
    })?;

    match (pool.sui_balance, pool.pool_token_balance) {
        (Some(0), Some(_)) => Some(1.0),
        (Some(sui_balance), Some(pool_token_balance)) => Some(pool_token_balance as f64 / sui_balance as f64),
        _ => None,
    }
}

fn activation_date(activation_epoch: u64, system_state: &SuiSystemState) -> Option<DateTime> {
    let epochs = i64::try_from(activation_epoch.checked_sub(system_state.epoch)?).ok()?;
    let epoch_duration_ms = i64::try_from(system_state.epoch_duration_ms?).ok()?;
    Some(DateTime::from_timestamp_millis(system_state.epoch_start_ms?.checked_add(epochs.checked_mul(epoch_duration_ms)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::proto::Bcs;
    use crate::rpc::proto::testkit::TEST_VALIDATOR_ADDRESS;

    const APY: f64 = 0.01484661182599185;

    #[test]
    fn test_map_rewards() {
        let rewards = SimulateTransactionResponse::mock_with_return_values(true, vec![Bcs::new("u64", 42u64.to_le_bytes().to_vec())]);
        let address = SimulateTransactionResponse::mock_with_return_values(true, vec![Bcs::new("address", vec![7; Address::LENGTH])]);

        assert_eq!(map_rewards(rewards.clone(), 1).unwrap(), vec![42]);
        assert_eq!(map_rewards(rewards, 2).unwrap_err().to_string(), "missing Sui rewards command outputs");
        assert_eq!(map_rewards(address, 1).unwrap_err().to_string(), "invalid Sui rewards BCS value");
        assert_eq!(
            map_rewards(SimulateTransactionResponse::mock_with_return_values(false, vec![]), 0).unwrap_err().to_string(),
            "Sui staking transaction simulation failed"
        );
    }

    #[test]
    fn test_map_validator_addresses() {
        let address = SimulateTransactionResponse::mock_with_return_values(true, vec![Bcs::new("address", vec![7; Address::LENGTH])]);
        let rewards = SimulateTransactionResponse::mock_with_return_values(true, vec![Bcs::new("u64", 42u64.to_le_bytes().to_vec())]);

        assert_eq!(map_validator_addresses(address.clone(), 1).unwrap(), vec![Address::from_bytes(&[7; Address::LENGTH]).unwrap()]);
        assert_eq!(map_validator_addresses(address, 2).unwrap_err().to_string(), "missing Sui validator address command outputs");
        assert_eq!(map_validator_addresses(rewards, 1).unwrap_err().to_string(), "invalid Sui validator address BCS value");
    }

    #[test]
    fn test_map_validator_apys_from_grpc_epoch_snapshots() {
        let validators = map_validator_apys(&[proto::Epoch::mock_with_validator_rate(100, 1.0), proto::Epoch::mock_with_validator_rate(99, (1.0 + APY).powf(1.0 / 365.0))]).unwrap();

        assert_eq!(validators.apys.len(), 1);
        assert_eq!(validators.apys[0].address, TEST_VALIDATOR_ADDRESS);
        assert!((validators.apys[0].apy - APY).abs() < 0.000000000001);
        assert!((map_staking_apy(validators).unwrap() - APY * 100.0).abs() < 0.000000001);
    }

    #[test]
    fn test_map_delegations() {
        let delegations: Vec<SuiStakeDelegation> = serde_json::from_str(include_str!("../../testdata/stakes.json")).unwrap();

        let result = map_delegations(delegations.clone(), &SuiSystemState::mock());
        assert_eq!(
            result.iter().map(|delegation| delegation.state).collect::<Vec<_>>(),
            vec![DelegationState::Active, DelegationState::Active, DelegationState::Active, DelegationState::Activating, DelegationState::Active]
        );
        assert_eq!(result[3].completion_date, Some(DateTime::from_timestamp_millis(1_750_086_400_000)));
        assert_eq!(result[0].completion_date, None);

        let result = map_delegations(
            delegations.clone(),
            &SuiSystemState {
                epoch_duration_ms: None,
                ..SuiSystemState::mock()
            },
        );
        assert_eq!(result[3].state, DelegationState::Activating);
        assert_eq!(result[3].completion_date, None);

        let result = map_delegations(delegations, &SuiSystemState { epoch: 860, ..SuiSystemState::mock() });
        assert_eq!(result.iter().map(|delegation| delegation.state).collect::<Vec<_>>(), vec![DelegationState::Active; 5]);
    }

    #[test]
    fn test_map_validators_uses_individual_apys() {
        let validators = map_validators(SuiValidators {
            apys: vec![
                SuiValidator {
                    address: "validator1".to_string(),
                    apy: 0.015625,
                },
                SuiValidator {
                    address: "validator2".to_string(),
                    apy: 0.03125,
                },
            ],
        });

        assert_eq!(
            validators.into_iter().map(|validator| (validator.id, validator.apr)).collect::<Vec<_>>(),
            vec![("validator1".to_string(), 1.5625), ("validator2".to_string(), 3.125)]
        );
    }
}
