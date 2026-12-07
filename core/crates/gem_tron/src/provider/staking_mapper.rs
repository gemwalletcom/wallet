use crate::address::TronAddress;
use crate::models::{ChainParametersResponse, TronAccount, TronReward, TronUnfrozen, TronVote, WitnessesList};
use crate::rpc::constants::{GET_WITNESS_127_PAY_PER_BLOCK, GET_WITNESS_PAY_PER_BLOCK};
use num_bigint::BigUint;
use primitives::{Address as _, Asset, AssetId, Chain, DateTime, DelegationBase, DelegationState, DelegationValidator};
use std::cmp::Reverse;
use std::collections::HashSet;

const WITNESS_ACTIVE_LENGTH: usize = 27;
const WITNESS_STANDBY_LENGTH: usize = 127;
const BLOCKS_PER_YEAR: f64 = 365.25 * 24.0 * 60.0 * 60.0 / 3.0;

pub struct WitnessRewards {
    block: f64,
    vote: f64,
}

pub fn map_witness_rewards(params: &ChainParametersResponse) -> WitnessRewards {
    let value = |key: &str, default: i64| params.chain_parameter.iter().find(|param| param.key == key).and_then(|param| param.value).unwrap_or(default) as f64 / 1_000_000.0;
    WitnessRewards {
        block: value(GET_WITNESS_PAY_PER_BLOCK, 16_000_000),
        vote: value(GET_WITNESS_127_PAY_PER_BLOCK, 160_000_000),
    }
}

pub fn map_staking_apy(rewards: &WitnessRewards, witnesses: &WitnessesList) -> f64 {
    let total_votes: i64 = witnesses.witnesses.iter().map(|witness| witness.vote_count.unwrap_or(0)).sum();
    if total_votes == 0 {
        return 0.0;
    }
    (rewards.block + rewards.vote) * BLOCKS_PER_YEAR / total_votes as f64 * 100.0
}

pub fn map_staking_delegations(account: TronAccount, reward: TronReward, witnesses: &WitnessesList, now: DateTime) -> Vec<DelegationBase> {
    let asset_id = Chain::Tron.as_asset_id();
    let unfreezes = account.unfrozen_v2.map(|unfrozen| map_unfreeze_delegations(unfrozen, &asset_id, now)).unwrap_or_default();
    let votes = account.votes.map(|votes| map_vote_delegations(votes, reward.reward, witnesses, &asset_id)).unwrap_or_default();

    unfreezes.into_iter().chain(votes).collect()
}

fn map_vote_delegations(votes: Vec<TronVote>, reward: u64, witnesses: &WitnessesList, asset_id: &AssetId) -> Vec<DelegationBase> {
    let witness_ids: HashSet<String> = witnesses.witnesses.iter().filter_map(|witness| Some(TronAddress::from_hex(&witness.address)?.encode())).collect();
    let total_votes: u64 = votes.iter().map(|vote| vote.vote_count).sum();
    let decimals = 10_u64.pow(Asset::from_chain(Chain::Tron).decimals);

    votes
        .into_iter()
        .filter(|vote| witness_ids.contains(&vote.vote_address))
        .map(|vote| {
            let proportional_reward = if total_votes > 0 { (reward as f64 * vote.vote_count as f64 / total_votes as f64) as u64 } else { 0 };
            DelegationBase {
                asset_id: asset_id.clone(),
                state: DelegationState::Active,
                balance: BigUint::from(vote.vote_count * decimals),
                shares: BigUint::from(vote.vote_count),
                rewards: BigUint::from(proportional_reward),
                completion_date: None,
                delegation_id: format!("vote_{}", vote.vote_address),
                validator_id: vote.vote_address,
            }
        })
        .collect()
}

pub fn map_unfreeze_delegations(unfrozen: Vec<TronUnfrozen>, asset_id: &AssetId, now: DateTime) -> Vec<DelegationBase> {
    let (expired, pending): (Vec<_>, Vec<_>) = unfrozen
        .into_iter()
        .filter_map(|item| Some((item.unfreeze_expire_time?, item.unfreeze_amount)))
        .partition(|(completion_date, _)| *completion_date <= now);

    let withdrawable = expired
        .iter()
        .map(|(completion_date, _)| *completion_date)
        .max()
        .map(|completion_date| unfreeze_delegation(asset_id, DelegationState::AwaitingWithdrawal, expired.iter().map(|(_, amount)| BigUint::from(*amount)).sum(), completion_date));

    pending
        .into_iter()
        .map(|(completion_date, amount)| unfreeze_delegation(asset_id, DelegationState::Pending, BigUint::from(amount), completion_date))
        .chain(withdrawable)
        .collect()
}

pub fn map_withdrawable_unfreeze(account: TronAccount, now: DateTime) -> BigUint {
    account
        .unfrozen_v2
        .map(|unfrozen| map_unfreeze_delegations(unfrozen, &Chain::Tron.as_asset_id(), now))
        .unwrap_or_default()
        .into_iter()
        .filter(|delegation| delegation.state == DelegationState::AwaitingWithdrawal)
        .map(|delegation| delegation.balance)
        .sum()
}

fn unfreeze_delegation(asset_id: &AssetId, state: DelegationState, balance: BigUint, completion_date: DateTime) -> DelegationBase {
    DelegationBase {
        asset_id: asset_id.clone(),
        state,
        balance,
        shares: BigUint::from(0u32),
        rewards: BigUint::from(0u32),
        completion_date: Some(completion_date),
        delegation_id: completion_date.timestamp().to_string(),
        validator_id: DelegationValidator::SYSTEM_ID.to_string(),
    }
}

pub fn map_staking_validators(witnesses: WitnessesList, rewards: &WitnessRewards) -> Vec<DelegationValidator> {
    let mut witnesses = witnesses.witnesses;
    witnesses.sort_by_key(|witness| Reverse(witness.vote_count.unwrap_or(0)));
    let standby_votes: i64 = witnesses.iter().take(WITNESS_STANDBY_LENGTH).map(|witness| witness.vote_count.unwrap_or(0)).sum();
    let mut validators: Vec<DelegationValidator> = witnesses
        .into_iter()
        .enumerate()
        .filter_map(|(rank, witness)| {
            Some(DelegationValidator::stake(
                Chain::Tron,
                TronAddress::from_hex(&witness.address)?.encode(),
                String::new(),
                rank < WITNESS_STANDBY_LENGTH,
                0.0,
                voter_apr(rank, witness.vote_count.unwrap_or(0), standby_votes, rewards),
            ))
        })
        .collect();

    validators.push(DelegationValidator::system(Chain::Tron));

    validators
}

fn voter_apr(rank: usize, votes: i64, standby_votes: i64, rewards: &WitnessRewards) -> f64 {
    if rank >= WITNESS_STANDBY_LENGTH || votes <= 0 {
        return 0.0;
    }
    let block_reward = if rank < WITNESS_ACTIVE_LENGTH {
        rewards.block * BLOCKS_PER_YEAR / WITNESS_ACTIVE_LENGTH as f64 / votes as f64
    } else {
        0.0
    };
    let vote_reward = rewards.vote * BLOCKS_PER_YEAR / standby_votes as f64;
    (block_reward + vote_reward) * 100.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ChainParameter, WitnessAccount};

    #[test]
    fn test_every_expired_unfreeze_is_one_withdrawal() {
        let now = DateTime::from_timestamp(1_000_000);
        let asset_id = Chain::Tron.as_asset_id();

        let delegations = map_unfreeze_delegations(vec![TronUnfrozen::mock(6, 900_000_000), TronUnfrozen::mock(4, 800_000_000)], &asset_id, now);

        assert_eq!(delegations.len(), 1);
        assert_eq!(delegations[0].state, DelegationState::AwaitingWithdrawal);
        assert_eq!(delegations[0].balance, BigUint::from(10u32));
    }

    #[test]
    fn test_an_unfreeze_still_locked_stays_on_its_own() {
        let now = DateTime::from_timestamp(1_000_000);
        let asset_id = Chain::Tron.as_asset_id();

        let delegations = map_unfreeze_delegations(vec![TronUnfrozen::mock(6, 900_000_000), TronUnfrozen::mock(4, 2_000_000_000)], &asset_id, now);

        assert_eq!(delegations.len(), 2);
        assert_eq!(delegations[0].state, DelegationState::Pending);
        assert_eq!(delegations[0].balance, BigUint::from(4u32));
        assert_eq!(delegations[1].state, DelegationState::AwaitingWithdrawal);
        assert_eq!(delegations[1].balance, BigUint::from(6u32));
    }

    #[test]
    fn test_map_vote_delegations_keeps_witness_votes() {
        let witness = TronAddress::from_hex(&WitnessesList::mock().witnesses[0].address).unwrap().encode();
        let votes = vec![
            TronVote {
                vote_address: witness.clone(),
                vote_count: 3,
            },
            TronVote {
                vote_address: "TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM".to_string(),
                vote_count: 1,
            },
        ];

        let delegations = map_vote_delegations(votes, 400, &WitnessesList::mock(), &Chain::Tron.as_asset_id());

        assert_eq!(delegations.len(), 1);
        assert_eq!(delegations[0].validator_id, witness);
        assert_eq!(delegations[0].rewards, BigUint::from(300u32));
    }

    #[test]
    fn test_map_withdrawable_unfreeze() {
        let now = DateTime::from_timestamp(1_000_000);
        let account = TronAccount {
            unfrozen_v2: Some(vec![TronUnfrozen::mock(6, 900_000_000), TronUnfrozen::mock(5, 800_000_000), TronUnfrozen::mock(4, 2_000_000_000)]),
            ..TronAccount::mock("TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM")
        };

        assert_eq!(map_withdrawable_unfreeze(account, now), BigUint::from(11u32));
        assert_eq!(map_withdrawable_unfreeze(TronAccount::mock("TJoSEwEqt7cT3TUwmEoUYnYs5cZR3xSukM"), now), BigUint::ZERO);
    }

    #[test]
    fn test_map_staking_validators() {
        let witnesses = WitnessesList::mock();
        let validators = map_staking_validators(witnesses, &WitnessRewards { block: 8.0, vote: 128.0 });

        assert_eq!(validators.len(), 3);

        assert_eq!(validators[0].chain, Chain::Tron);
        assert_eq!(validators[0].id, "TJApZYJwPKuQR7tL6FmvD6jDjbYpHESZGH");
        assert_eq!(validators[0].name, "");
        assert!(validators[0].is_active);
        assert_eq!(validators[0].commission, 0.0);

        assert_eq!(validators[1].id, "TEqyWRKCzREYC2bK2fc3j7pp8XjAa6tJK1");
        assert!(validators[1].is_active);

        assert_eq!(validators[2].id, DelegationValidator::SYSTEM_ID);
        assert_eq!(validators[2].name, DelegationValidator::SYSTEM_NAME);
        assert!(validators[2].is_active);
    }

    #[test]
    fn test_map_staking_validators_by_vote_rank() {
        let witnesses = WitnessesList {
            witnesses: (1..=128).map(WitnessAccount::mock_with_vote_count).collect(),
        };
        let validators = map_staking_validators(witnesses, &WitnessRewards { block: 8.0, vote: 128.0 });

        assert_eq!(validators[0].id, TronAddress::from_hex(&WitnessAccount::mock_with_vote_count(128).address).unwrap().encode());
        assert_eq!(validators.iter().map(|validator| validator.is_active).collect::<Vec<_>>(), [vec![true; 127], vec![false, true]].concat());
    }

    #[test]
    fn test_map_staking_validators_apr_by_rank() {
        let witnesses = WitnessesList {
            witnesses: [vec![200; 27], vec![100; 100], vec![50]].concat().into_iter().map(WitnessAccount::mock_with_vote_count).collect(),
        };
        let validators = map_staking_validators(witnesses, &WitnessRewards { block: 27.0, vote: 154.0 });

        assert_eq!(validators[0].apr, 1.5 * BLOCKS_PER_YEAR);
        assert_eq!(validators[26].apr, 1.5 * BLOCKS_PER_YEAR);
        assert_eq!(validators[27].apr, BLOCKS_PER_YEAR);
        assert_eq!(validators[126].apr, BLOCKS_PER_YEAR);
        assert_eq!(validators[127].apr, 0.0);
    }

    #[test]
    fn test_map_staking_apy() {
        let params = ChainParametersResponse {
            chain_parameter: vec![ChainParameter::mock(GET_WITNESS_PAY_PER_BLOCK, 8_000_000), ChainParameter::mock(GET_WITNESS_127_PAY_PER_BLOCK, 128_000_000)],
        };
        let rewards = map_witness_rewards(&params);

        assert_eq!(rewards.block, 8.0);
        assert_eq!(rewards.vote, 128.0);
        assert_eq!(map_staking_apy(&rewards, &WitnessesList::mock()), 136.0 * BLOCKS_PER_YEAR / 1_500_000.0 * 100.0);
        assert_eq!(map_staking_apy(&rewards, &WitnessesList { witnesses: vec![] }), 0.0);
    }
}
