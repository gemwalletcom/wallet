use std::error::Error;

use gem_evm::{
    contracts::IERC20,
    multicall3::{IMulticall3, decode_call3_return},
    u256::u256_to_biguint,
};
use num_bigint::BigUint;
use primitives::{
    AssetBalance, AssetId, Chain, Resource,
    asset_balance::{Balance, BalanceMetadata},
};

use crate::models::{TronAccount, TronAccountUsage, TronReward};

pub fn map_coin_balance(account: &TronAccount) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
    let (frozen, locked) = frozen_resources(account);
    Ok(AssetBalance::new_balance(
        AssetId::from_chain(Chain::Tron),
        Balance {
            frozen,
            locked,
            ..Balance::coin_balance(BigUint::from(account.balance.unwrap_or(0)))
        },
    ))
}

fn frozen_resources(account: &TronAccount) -> (BigUint, BigUint) {
    let (bandwidth, energy) = account.frozen_v2.as_deref().unwrap_or_default().iter().fold((0u64, 0u64), |(bandwidth, energy), frozen| match frozen.resource() {
        Some(Resource::Bandwidth) => (bandwidth + frozen.amount, energy),
        Some(Resource::Energy) => (bandwidth, energy + frozen.amount),
        None => (bandwidth, energy),
    });
    (BigUint::from(bandwidth), BigUint::from(energy))
}

pub fn map_token_balances(token_ids: Vec<String>, results: Vec<IMulticall3::Result>) -> Result<Vec<AssetBalance>, Box<dyn Error + Sync + Send>> {
    if token_ids.len() != results.len() {
        return Err(format!("Tron multicall returned {} results for {} tokens", results.len(), token_ids.len()).into());
    }
    Ok(token_ids
        .into_iter()
        .zip(results)
        .filter_map(|(token_id, result)| {
            let balance = decode_call3_return::<IERC20::balanceOfCall>(&result).ok()?;
            Some(AssetBalance::new(AssetId::from(Chain::Tron, Some(token_id)), u256_to_biguint(&balance)))
        })
        .collect())
}

pub fn map_metadata_from_usage(usage: &TronAccountUsage, votes: u32) -> BalanceMetadata {
    let energy_total = usage.energy_limit;
    let energy_available = energy_total.saturating_sub(usage.energy_used);
    let bandwidth_total = usage.free_net_limit + usage.net_limit;
    let bandwidth_available = usage.free_net_limit.saturating_sub(usage.free_net_used) + usage.net_limit.saturating_sub(usage.net_used);

    BalanceMetadata {
        votes,
        energy_available: energy_available as u32,
        energy_total: energy_total as u32,
        bandwidth_available: bandwidth_available as u32,
        bandwidth_total: bandwidth_total as u32,
    }
}

pub fn map_staking_balance(account: &TronAccount, reward: &TronReward, usage: &TronAccountUsage) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
    let (frozen, locked) = frozen_resources(account);
    let votes: u64 = account.votes.as_ref().map_or(0, |votes| votes.iter().map(|vote| vote.vote_count).sum());
    let pending_amount: u64 = account.unfrozen_v2.as_ref().map_or(0, |unfrozen_list| unfrozen_list.iter().map(|unfrozen| unfrozen.unfreeze_amount).sum());
    let metadata = map_metadata_from_usage(usage, votes as u32);

    Ok(AssetBalance::new_balance(
        AssetId::from_chain(Chain::Tron),
        new_stake_balance(
            frozen,
            locked,
            BigUint::from(0u32),
            BigUint::from(pending_amount),
            BigUint::from(reward.reward),
            metadata,
        ),
    ))
}

pub fn map_balance_staking(account: &TronAccount, reward: &TronReward, usage: &TronAccountUsage) -> Result<AssetBalance, Box<dyn Error + Sync + Send>> {
    if account.is_staking() || reward.reward > 0 {
        map_staking_balance(account, reward, usage)
    } else {
        let metadata = map_metadata_from_usage(usage, 0);
        Ok(AssetBalance::new_balance(
            AssetId::from_chain(Chain::Tron),
            new_stake_balance(BigUint::from(0u32), BigUint::from(0u32), BigUint::from(0u32), BigUint::from(0u32), BigUint::from(0u32), metadata),
        ))
    }
}

fn new_stake_balance(frozen: BigUint, locked: BigUint, staked: BigUint, pending: BigUint, rewards: BigUint, metadata: BalanceMetadata) -> Balance {
    Balance {
        frozen,
        locked,
        ..Balance::stake_balance_with_metadata(staked, pending, Some(rewards), Some(metadata))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{TriggerConstantContractResponse, TronAccount, TronFrozen, TronReward, TronUnfrozen, TronVote};
    use alloy_sol_types::SolCall;
    use primitives::{
        AssetId, Chain,
        asset_constants::{TRON_USDT_ASSET_ID, TRON_USDT_TOKEN_ID},
    };
    use serde_json;

    #[test]
    fn test_map_coin_balance_with_real_payload() {
        let account: TronAccount = serde_json::from_str(include_str!("../../testdata/balance_coin.json")).unwrap();
        let balance = map_coin_balance(&account).unwrap();

        assert_eq!(balance.asset_id, AssetId::from_chain(Chain::Tron));
        assert_eq!(balance.balance.available, BigUint::from(2928601454_u64));
    }

    #[test]
    fn test_map_token_balances_skips_failed_calls() {
        let response: TriggerConstantContractResponse = serde_json::from_str(include_str!("../../testdata/trigger_constant_contract_multicall_balances.json")).unwrap();
        let results = IMulticall3::aggregate3Call::abi_decode_returns(&primitives::decode_hex(response.get_constant_result().unwrap()).unwrap()).unwrap();
        let token_ids = vec![TRON_USDT_TOKEN_ID.to_string(), "TKzxdSv2FZKQrEqkKVgp5DcwEXBEKMg2Ax".to_string(), "TWd4WrZ9wn84f5x1hZhL4DHvk738ns5jwb".to_string()];

        assert_eq!(map_token_balances(token_ids, results.clone()).unwrap(), vec![AssetBalance::new(TRON_USDT_ASSET_ID.clone(), BigUint::from(310269833002037_u64))]);
        assert!(map_token_balances(vec![TRON_USDT_TOKEN_ID.to_string()], results).is_err());
    }

    #[test]
    fn test_map_coin_balance_zero_balance() {
        let account = TronAccount {
            balance: None,
            address: Some("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()),
            owner_permission: None,
            active_permission: None,
            votes: None,
            frozen_v2: None,
            unfrozen_v2: None,
        };

        let balance = map_coin_balance(&account).unwrap();
        assert_eq!(balance.balance.available, BigUint::from(0u32));
    }

    #[test]
    fn test_map_staking_balance() {
        let account = TronAccount {
            balance: Some(1000),
            address: Some("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()),
            owner_permission: None,
            active_permission: None,
            votes: None,
            frozen_v2: Some(vec![
                TronFrozen {
                    frozen_type: Some("BANDWIDTH".to_string()),
                    amount: 5000000,
                },
                TronFrozen {
                    frozen_type: Some("ENERGY".to_string()),
                    amount: 3000000,
                },
                TronFrozen {
                    frozen_type: Some("TRON_POWER".to_string()),
                    amount: 4000000,
                },
                TronFrozen {
                    frozen_type: Some("UNKNOWN".to_string()),
                    amount: 6000000,
                },
            ]),
            unfrozen_v2: Some(vec![TronUnfrozen::mock(2000000, 1234567890)]),
        };

        let reward = TronReward { reward: 100000 };
        let usage = TronAccountUsage {
            energy_limit: 1000000,
            energy_used: 500000,
            free_net_limit: 1000000,
            free_net_used: 500000,
            net_used: 200000,
            net_limit: 1000000,
        };

        let balance = map_staking_balance(&account, &reward, &usage).unwrap();
        let coin = map_coin_balance(&account).unwrap();

        assert_eq!(balance.asset_id, AssetId::from_chain(Chain::Tron));
        assert_eq!(balance.balance.frozen, BigUint::from(5000000_u64));
        assert_eq!(balance.balance.locked, BigUint::from(3000000_u64));
        assert_eq!((coin.balance.available, coin.balance.frozen, coin.balance.locked), (BigUint::from(1000_u64), BigUint::from(5000000_u64), BigUint::from(3000000_u64)), "the coin carries the frozen resources the staking balance reports");
        assert_eq!(balance.balance.staked, BigUint::from(0_u64));
        assert_eq!(balance.balance.pending, BigUint::from(2000000_u64));
        assert_eq!(balance.balance.rewards, BigUint::from(100000_u64));
    }

    #[test]
    fn test_map_staking_balance_empty_fields() {
        let account = TronAccount {
            balance: Some(1000),
            address: Some("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()),
            owner_permission: None,
            active_permission: None,
            votes: None,
            frozen_v2: None,
            unfrozen_v2: None,
        };

        let reward = TronReward { reward: 0 };
        let usage = TronAccountUsage {
            energy_limit: 1000000,
            energy_used: 500000,
            free_net_limit: 1000000,
            free_net_used: 500000,
            net_used: 200000,
            net_limit: 1000000,
        };
        let balance = map_staking_balance(&account, &reward, &usage).unwrap();

        assert_eq!(balance.asset_id, AssetId::from_chain(Chain::Tron));
        assert_eq!(balance.balance.frozen, BigUint::from(0_u64));
        assert_eq!(balance.balance.locked, BigUint::from(0_u64));
        assert_eq!(balance.balance.staked, BigUint::from(0_u64));
        assert_eq!(balance.balance.pending, BigUint::from(0_u64));
        assert_eq!(balance.balance.rewards, BigUint::from(0_u64));
    }

    #[test]
    fn test_map_staking_balance_with_votes() {
        let account = TronAccount {
            balance: Some(1000),
            address: Some("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()),
            owner_permission: None,
            active_permission: None,
            votes: Some(vec![
                TronVote {
                    vote_address: "TJApZYJwPKuQR7tL6FmvD6jDjbYpHESZGH".to_string(),
                    vote_count: 3000000,
                },
                TronVote {
                    vote_address: "TEqyWRKCzREYC2bK2fc3j7pp8XjAa6tJK1".to_string(),
                    vote_count: 2000000,
                },
            ]),
            frozen_v2: Some(vec![TronFrozen {
                frozen_type: Some("BANDWIDTH".to_string()),
                amount: 8000000,
            }]),
            unfrozen_v2: None,
        };

        let reward = TronReward { reward: 50000 };
        let usage = TronAccountUsage {
            energy_limit: 1000000,
            energy_used: 500000,
            free_net_limit: 1000000,
            free_net_used: 500000,
            net_used: 200000,
            net_limit: 1000000,
        };

        let balance = map_staking_balance(&account, &reward, &usage).unwrap();

        assert_eq!(balance.asset_id, AssetId::from_chain(Chain::Tron));
        assert_eq!(balance.balance.metadata.unwrap().votes, 5000000);
        assert_eq!(balance.balance.frozen, BigUint::from(8000000_u64));
        assert_eq!(balance.balance.locked, BigUint::from(0_u64));
        assert_eq!(balance.balance.staked, BigUint::from(0_u64));
        assert_eq!(balance.balance.pending, BigUint::from(0_u64));
        assert_eq!(balance.balance.rewards, BigUint::from(50000_u64));
    }

    #[test]
    fn test_map_staking_balance_metadata() {
        let account = TronAccount {
            balance: Some(1000),
            address: Some("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()),
            owner_permission: None,
            active_permission: None,
            votes: None,
            frozen_v2: Some(vec![TronFrozen {
                frozen_type: Some("ENERGY".to_string()),
                amount: 1000000,
            }]),
            unfrozen_v2: None,
        };

        let reward = TronReward { reward: 50000 };
        let usage = TronAccountUsage {
            energy_limit: 2000000,
            energy_used: 800000,
            free_net_limit: 1500,
            free_net_used: 500,
            net_used: 0,
            net_limit: 5000,
        };

        let balance = map_staking_balance(&account, &reward, &usage).unwrap();
        let metadata = balance.balance.metadata.as_ref().unwrap();

        assert_eq!(metadata.energy_available, 1200000);
        assert_eq!(metadata.energy_total, 2000000);
        assert_eq!(metadata.bandwidth_available, 6000);
        assert_eq!(metadata.bandwidth_total, 6500);
    }

    #[test]
    fn test_new_stake_balance() {
        let metadata = BalanceMetadata {
            votes: 0,
            energy_available: 1000,
            energy_total: 2000,
            bandwidth_available: 500,
            bandwidth_total: 1000,
        };

        let balance = new_stake_balance(BigUint::from(100_u64), BigUint::from(200_u64), BigUint::from(300_u64), BigUint::from(400_u64), BigUint::from(500_u64), metadata.clone());

        assert_eq!(balance.available, BigUint::from(0_u32));
        assert_eq!(balance.frozen, BigUint::from(100_u64));
        assert_eq!(balance.locked, BigUint::from(200_u64));
        assert_eq!(balance.staked, BigUint::from(300_u64));
        assert_eq!(balance.pending, BigUint::from(400_u64));
        assert_eq!(balance.rewards, BigUint::from(500_u64));
        assert_eq!(balance.reserved, BigUint::from(0_u32));
        assert_eq!(balance.withdrawable, BigUint::from(0_u32));
        assert_eq!(balance.metadata, Some(metadata));
    }

    #[test]
    fn test_map_staking_balance_metadata_with_none_values() {
        let account = TronAccount {
            balance: None,
            address: Some("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()),
            owner_permission: None,
            active_permission: None,
            votes: None,
            frozen_v2: None,
            unfrozen_v2: None,
        };

        let reward = TronReward { reward: 0 };
        let usage = TronAccountUsage::mock(0, 0, 0);

        let balance = map_staking_balance(&account, &reward, &usage).unwrap();
        let metadata = balance.balance.metadata.as_ref().unwrap();

        assert_eq!(metadata.energy_available, 0);
        assert_eq!(metadata.energy_total, 0);
        assert_eq!(metadata.bandwidth_available, 0);
        assert_eq!(metadata.bandwidth_total, 0);
    }

    #[test]
    fn test_map_balance_staking_non_staker() {
        let account = TronAccount {
            balance: Some(1000),
            address: Some("TEB39Rt69QkgD1BKhqaRNqGxfQzCarkRCb".to_string()),
            owner_permission: None,
            active_permission: None,
            votes: None,
            frozen_v2: None,
            unfrozen_v2: None,
        };
        let reward = TronReward { reward: 0 };
        let usage = TronAccountUsage {
            energy_limit: 0,
            energy_used: 0,
            free_net_limit: 600,
            free_net_used: 100,
            net_used: 0,
            net_limit: 0,
        };

        let balance = map_balance_staking(&account, &reward, &usage).unwrap();
        let metadata = balance.balance.metadata.unwrap();

        assert_eq!(metadata.bandwidth_available, 500);
        assert_eq!(metadata.bandwidth_total, 600);
        assert_eq!(metadata.votes, 0);

        let balance = map_balance_staking(&account, &TronReward { reward: 7 }, &usage).unwrap();

        assert_eq!(balance.balance.rewards, BigUint::from(7u32), "rewards stay after every unstake is withdrawn");
    }

    #[test]
    fn test_map_metadata_from_usage() {
        let usage = TronAccountUsage {
            energy_limit: 1000000,
            energy_used: 500000,
            free_net_limit: 1500,
            free_net_used: 500,
            net_used: 200,
            net_limit: 5000,
        };

        let metadata = map_metadata_from_usage(&usage, 100);

        assert_eq!(metadata.votes, 100);
        assert_eq!(metadata.energy_available, 500000);
        assert_eq!(metadata.energy_total, 1000000);
        assert_eq!(metadata.bandwidth_available, 5800);
        assert_eq!(metadata.bandwidth_total, 6500);
    }
}
