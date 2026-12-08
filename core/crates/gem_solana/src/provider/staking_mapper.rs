use crate::models::{Clock, EpochInfo, TokenAccountInfo, VoteAccount};
use num_bigint::BigUint;
use primitives::{AssetId, Chain, DateTime, DelegationBase, DelegationState, DelegationValidator};
use std::time::Duration;

pub fn calculate_network_apy(inflation_rate: f64, total_supply: u64, total_active_stake: u64) -> f64 {
    if total_active_stake == 0 {
        return 0.0;
    }

    inflation_rate * (total_supply as f64 / total_active_stake as f64) * 100.0
}

pub fn map_staking_validators(vote_accounts: Vec<VoteAccount>, chain: Chain, network_apy: f64) -> Vec<DelegationValidator> {
    vote_accounts
        .into_iter()
        .map(|validator| {
            let commission_rate = validator.commission as f64 / 100.0;
            let is_active = true;
            let validator_apr = if is_active { network_apy - (network_apy * commission_rate) } else { 0.0 };

            DelegationValidator::stake(chain, validator.vote_pubkey, String::new(), is_active, validator.commission as f64, validator_apr)
        })
        .collect()
}

fn epoch_end_date(epoch: &EpochInfo, clock: &Clock) -> Option<DateTime> {
    if clock.epoch != epoch.epoch {
        return None;
    }
    let elapsed_millis = u64::try_from(clock.unix_timestamp.saturating_sub(clock.epoch_start_timestamp)).ok()?.saturating_mul(1000);
    let epoch_millis = elapsed_millis.saturating_mul(epoch.slots_in_epoch).checked_div(epoch.slot_index)?;
    Some(DateTime::from_timestamp(clock.epoch_start_timestamp) + Duration::from_millis(epoch_millis))
}

pub fn map_staking_delegations(stake_accounts: Vec<TokenAccountInfo>, epoch: EpochInfo, clock: Clock, asset_id: AssetId) -> Vec<DelegationBase> {
    let epoch_end_date = epoch_end_date(&epoch, &clock);
    stake_accounts
        .into_iter()
        .filter_map(|account| {
            if let Some(stake_info) = &account.account.data.parsed.info.stake {
                let balance = BigUint::from(account.account.lamports);
                let validator_id = stake_info.delegation.voter.clone();

                let activation_epoch = stake_info.delegation.activation_epoch;
                let deactivation_epoch = stake_info.delegation.deactivation_epoch;

                let is_active = deactivation_epoch == u64::MAX;

                let state = if !is_active {
                    if deactivation_epoch == epoch.epoch {
                        DelegationState::Deactivating
                    } else if deactivation_epoch < epoch.epoch {
                        DelegationState::AwaitingWithdrawal
                    } else {
                        DelegationState::Active
                    }
                } else if activation_epoch == epoch.epoch {
                    DelegationState::Activating
                } else if activation_epoch <= epoch.epoch {
                    DelegationState::Active
                } else {
                    DelegationState::Pending
                };

                let completion_date = match state {
                    DelegationState::Activating | DelegationState::Deactivating => epoch_end_date,
                    DelegationState::Active | DelegationState::Pending | DelegationState::Inactive | DelegationState::AwaitingWithdrawal => None,
                };

                let rewards = BigUint::from(0u32);

                return Some(DelegationBase {
                    asset_id: asset_id.clone(),
                    state,
                    balance,
                    shares: BigUint::from(0u32),
                    rewards,
                    completion_date,
                    delegation_id: account.pubkey.clone(),
                    validator_id,
                });
            }
            None
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Clock, EpochInfo, TokenAccountInfo, VoteAccount};
    use primitives::{AssetId, Chain, DelegationState};

    #[test]
    fn test_map_staking_validators() {
        let vote_accounts = vec![VoteAccount {
            vote_pubkey: "validator1".to_string(),
            node_pubkey: "node1".to_string(),
            commission: 5,
            activated_stake: 1_000_000,
        }];

        let result = map_staking_validators(vote_accounts, Chain::Solana, 8.0);

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].id, "validator1");
        assert_eq!(result[0].commission, 5.0);
        assert_eq!(result[0].apr, 7.6);
    }

    #[test]
    fn test_calculate_network_apy() {
        let apy = calculate_network_apy(0.125, 400, 100);

        assert_eq!(apy, 50.0);
    }

    #[test]
    fn test_map_staking_delegations() {
        let result = map_staking_delegations(vec![TokenAccountInfo::mock_stake(100, u64::MAX)], EpochInfo::mock(0), Clock::mock(), AssetId::from_chain(Chain::Solana));

        assert_eq!(result.len(), 1);
        assert_eq!(result[0].validator_id, "validator1");
        assert_eq!(result[0].balance.to_string(), "1000000");
        assert_eq!(result[0].state, DelegationState::Active);
        assert_eq!(result[0].completion_date, None);
    }

    #[test]
    fn test_map_staking_delegations_completion_date() {
        let epoch = |epoch: u64, slot_index: u64| EpochInfo { epoch, slot_index, slots_in_epoch: 432_000 };
        let deactivating = |epoch: EpochInfo| map_staking_delegations(vec![TokenAccountInfo::mock_stake(100, epoch.epoch)], epoch, Clock::mock(), AssetId::from_chain(Chain::Solana))[0].clone();

        assert_eq!(deactivating(epoch(1_059, 253_049)).state, DelegationState::Deactivating);
        assert_eq!(deactivating(epoch(1_059, 253_049)).completion_date, Some(DateTime::from_timestamp_millis(1_792_214_762_638)));
        assert_eq!(deactivating(epoch(1_059, 0)).completion_date, None);
        assert_eq!(deactivating(epoch(1_060, 1_000)).completion_date, None);
    }
}
