use std::collections::{HashMap, HashSet};

use num_bigint::BigInt;
use primitives::{Asset, AssetId, Chain, SimulationBalanceChange, SimulationBalanceRequirement, SimulationHeader, SimulationResult, SimulationWarning};
use serde_json::Value;

use crate::models::{SimulateTransactionResult, TokenBalance};

pub fn map_simulation_result(account_keys: &[String], signer_addresses: &HashSet<String>, simulation: SimulateTransactionResult) -> SimulationResult {
    if let Some(warning) = simulation_error_warning(&simulation) {
        return SimulationResult::new(vec![warning], vec![]);
    }

    let balance_changes = map_balance_changes(
        account_keys,
        signer_addresses,
        &simulation.pre_balances,
        &simulation.post_balances,
        &simulation.pre_token_balances.unwrap_or_default(),
        &simulation.post_token_balances.unwrap_or_default(),
    );
    let header = outgoing_token_header(&balance_changes);

    SimulationResult {
        balance_changes,
        header,
        ..Default::default()
    }
}

fn outgoing_token_header(balance_changes: &[SimulationBalanceChange]) -> Option<SimulationHeader> {
    let outgoing_tokens = balance_changes.iter().filter_map(|change| {
        change.asset_id.token_id.as_ref()?;
        (change.value < BigInt::ZERO).then_some((change, -change.value.clone()))
    });
    let mut outgoing_tokens = outgoing_tokens.take(2);
    let (change, value) = outgoing_tokens.next()?;
    if outgoing_tokens.next().is_some() {
        return None;
    }

    Some(SimulationHeader {
        asset_id: change.asset_id.clone(),
        value: value.to_biguint(),
        is_unlimited: false,
    })
}

fn simulation_error_warning(simulation: &SimulateTransactionResult) -> Option<SimulationWarning> {
    let message = match simulation.err.as_ref()? {
        Value::String(message) => message.clone(),
        error => error.to_string(),
    };
    Some(match simulation.is_insufficient_balance() {
        true => SimulationWarning::insufficient_balance(message, balance_requirement(simulation)),
        false => SimulationWarning::execution_error(message),
    })
}

fn balance_requirement(simulation: &SimulateTransactionResult) -> Option<SimulationBalanceRequirement> {
    let available = BigInt::from(*simulation.pre_balances.first()?);
    let shortfall = simulation.lamports_shortfall()?;
    Some(SimulationBalanceRequirement { required: &available + shortfall, available })
}

fn map_balance_changes(account_keys: &[String], signer_addresses: &HashSet<String>, pre_balances: &[u64], post_balances: &[u64], pre_token_balances: &[TokenBalance], post_token_balances: &[TokenBalance]) -> Vec<SimulationBalanceChange> {
    let mut deltas: HashMap<AssetId, BigInt> = HashMap::new();
    let mut decimals: HashMap<AssetId, u32> = HashMap::new();
    for (asset_id, value, asset_decimals) in signer_asset_values(account_keys, signer_addresses, post_balances, post_token_balances) {
        *deltas.entry(asset_id.clone()).or_default() += value;
        decimals.insert(asset_id, asset_decimals);
    }
    for (asset_id, value, asset_decimals) in signer_asset_values(account_keys, signer_addresses, pre_balances, pre_token_balances) {
        *deltas.entry(asset_id.clone()).or_default() -= value;
        decimals.entry(asset_id).or_insert(asset_decimals);
    }

    let mut balance_changes: Vec<SimulationBalanceChange> = deltas
        .into_iter()
        .filter(|(_, value)| *value != BigInt::from(0))
        .map(|(asset_id, value)| SimulationBalanceChange {
            decimals: decimals.get(&asset_id).copied().unwrap_or_default(),
            value,
            name: None,
            symbol: None,
            asset_id,
        })
        .collect();
    balance_changes.sort_by_key(|change| change.asset_id.to_string());
    balance_changes
}

fn signer_asset_values(account_keys: &[String], signer_addresses: &HashSet<String>, balances: &[u64], token_balances: &[TokenBalance]) -> Vec<(AssetId, BigInt, u32)> {
    let mut values: Vec<(AssetId, BigInt, u32)> = token_balances
        .iter()
        .filter(|token_balance| signer_addresses.contains(&token_balance.owner))
        .map(|token_balance| {
            (
                AssetId::from_token(Chain::Solana, &token_balance.mint),
                BigInt::from(token_balance.get_amount()),
                u32::from(token_balance.ui_token_amount.decimals),
            )
        })
        .collect();

    let native_decimals = Asset::from_chain(Chain::Solana).decimals;
    for (index, address) in account_keys.iter().enumerate() {
        if !signer_addresses.contains(address) {
            continue;
        }
        if let Some(balance) = balances.get(index) {
            values.push((AssetId::from_chain(Chain::Solana), BigInt::from(*balance), native_decimals));
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::BigUint;
    use primitives::asset_constants::{SOLANA_USDC_ASSET_ID, SOLANA_USDC_TOKEN_ID};
    use primitives::{SimulationSeverity, SimulationWarningType};

    #[test]
    fn test_map_balance_changes() {
        let account_keys = vec!["wallet".to_string(), "recipient".to_string()];
        let pre_balances = vec![1_000_000_000, 0];
        let post_balances = vec![899_995_000, 100_000_000];
        let pre_tokens = vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 1_000_000)];
        let post_tokens = vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 250_000)];

        let changes = map_balance_changes(&account_keys, &HashSet::from(["wallet".to_string()]), &pre_balances, &post_balances, &pre_tokens, &post_tokens);

        assert_eq!(
            changes,
            vec![
                SimulationBalanceChange::mock(AssetId::from_chain(Chain::Solana), BigInt::from(-100005000i64), 9),
                SimulationBalanceChange::mock(SOLANA_USDC_ASSET_ID.clone(), BigInt::from(-750000i64), 6),
            ]
        );
    }

    #[test]
    fn test_map_simulation_result_uses_single_outgoing_token_as_header() {
        let result = map_simulation_result(
            &["wallet".to_string()],
            &HashSet::from(["wallet".to_string()]),
            SimulateTransactionResult {
                err: None,
                pre_balances: vec![1_000_000_000],
                post_balances: vec![999_995_000],
                pre_token_balances: Some(vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 20_000_000)]),
                post_token_balances: Some(vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 1_000_000)]),
                units_consumed: None,
                logs: vec![],
            },
        );

        assert_eq!(
            result.header,
            Some(SimulationHeader {
                asset_id: SOLANA_USDC_ASSET_ID.clone(),
                value: Some(BigUint::from(19_000_000u32)),
                is_unlimited: false,
            })
        );
    }

    #[test]
    fn test_outgoing_token_header_rejects_ambiguous_assets() {
        let other_asset = AssetId::from_token(Chain::Solana, "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB");
        let changes = vec![
            SimulationBalanceChange::mock(SOLANA_USDC_ASSET_ID.clone(), BigInt::from(-19000000i64), 6),
            SimulationBalanceChange::mock(other_asset, BigInt::from(-1000000i64), 6),
        ];

        assert_eq!(outgoing_token_header(&changes), None);
    }

    #[test]
    fn test_map_balance_changes_ignores_non_signers() {
        let account_keys = vec!["wallet".to_string(), "recipient".to_string()];
        let pre_balances = vec![1_000_000_000, 0];
        let post_balances = vec![999_995_000, 5_000_000];
        let pre_tokens = vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "recipient", 1_000_000)];
        let post_tokens = vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "recipient", 2_000_000)];

        let changes = map_balance_changes(&account_keys, &HashSet::from(["wallet".to_string()]), &pre_balances, &post_balances, &pre_tokens, &post_tokens);

        assert_eq!(changes, vec![SimulationBalanceChange::mock(AssetId::from_chain(Chain::Solana), BigInt::from(-5000i64), 9)]);
    }

    #[test]
    fn test_map_balance_changes_token_account_close() {
        let account_keys = vec!["wallet".to_string()];
        let pre_tokens = vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 1_000_000)];

        let changes = map_balance_changes(&account_keys, &HashSet::from(["wallet".to_string()]), &[1_000_000_000], &[1_000_000_000], &pre_tokens, &[]);

        assert_eq!(changes, vec![SimulationBalanceChange::mock(SOLANA_USDC_ASSET_ID.clone(), BigInt::from(-1000000i64), 6)]);
    }

    #[test]
    fn test_map_balance_changes_shows_native_alongside_tokens_in_token_swap() {
        let account_keys = vec!["wallet".to_string()];
        let other_mint = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";
        let pre_tokens = vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 1_000_000)];
        let post_tokens = vec![TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 0), TokenBalance::mock(other_mint, "wallet", 2_000_000)];

        let changes = map_balance_changes(&account_keys, &HashSet::from(["wallet".to_string()]), &[1_000_000_000], &[997_960_720], &pre_tokens, &post_tokens);

        assert_eq!(changes.len(), 3);
        assert!(changes.iter().any(|change| change.asset_id.token_id.is_none() && change.value == BigInt::from(-2039280i64)));
        assert!(changes.iter().any(|change| change.value == BigInt::from(-1000000i64)));
        assert!(changes.iter().any(|change| change.value == BigInt::from(2000000i64)));
    }

    #[test]
    fn test_map_balance_changes_nets_multiple_signers() {
        let account_keys = vec!["wallet".to_string(), "cosigner".to_string()];

        let changes = map_balance_changes(&account_keys, &HashSet::from(["wallet".to_string(), "cosigner".to_string()]), &[1_000_000_000, 50_000], &[999_995_000, 65_000], &[], &[]);

        assert_eq!(changes, vec![SimulationBalanceChange::mock(AssetId::from_chain(Chain::Solana), BigInt::from(10000i64), 9)]);
    }

    #[test]
    fn test_map_balance_changes_uses_selected_signer_without_netting_cosigner_tokens() {
        let account_keys = vec!["cosigner".to_string(), "wallet".to_string()];
        let wrapped_sol_mint = "So11111111111111111111111111111111111111112";
        let pre_tokens = vec![
            TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 1_000_000),
            TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "cosigner", 0),
            TokenBalance::mock(wrapped_sol_mint, "cosigner", 12_510_000),
        ];
        let post_tokens = vec![
            TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "wallet", 0),
            TokenBalance::mock(SOLANA_USDC_TOKEN_ID, "cosigner", 1_000_000),
            TokenBalance::mock(wrapped_sol_mint, "cosigner", 0),
        ];

        let changes = map_balance_changes(&account_keys, &HashSet::from(["wallet".to_string()]), &[500_000, 10_000_000], &[500_000, 22_500_000], &pre_tokens, &post_tokens);

        assert_eq!(
            changes,
            vec![
                SimulationBalanceChange::mock(AssetId::from_chain(Chain::Solana), BigInt::from(12500000i64), 9),
                SimulationBalanceChange::mock(SOLANA_USDC_ASSET_ID.clone(), BigInt::from(-1000000i64), 6),
            ]
        );
    }

    #[test]
    fn test_map_balance_changes_ignores_loaded_account_balances_without_keys() {
        let account_keys = vec!["wallet".to_string()];

        let changes = map_balance_changes(&account_keys, &HashSet::from(["wallet".to_string()]), &[1_000_000_000, 10, 20], &[999_995_000, 1_000, 2_000], &[], &[]);

        assert_eq!(changes, vec![SimulationBalanceChange::mock(AssetId::from_chain(Chain::Solana), BigInt::from(-5000i64), 9)]);
    }

    #[test]
    fn test_map_simulation_result_returns_validation_warning_for_failed_simulation() {
        let result = map_simulation_result(
            &[],
            &HashSet::new(),
            SimulateTransactionResult {
                err: Some(serde_json::json!({"InstructionError":[1, "InvalidArgument"]})),
                pre_balances: vec![],
                post_balances: vec![],
                pre_token_balances: None,
                post_token_balances: None,
                units_consumed: None,
                logs: vec![],
            },
        );

        assert_eq!(
            result.warnings,
            vec![SimulationWarning::new(
                SimulationSeverity::Warning,
                SimulationWarningType::ValidationError,
                Some("{\"InstructionError\":[1,\"InvalidArgument\"]}".to_string()),
            )]
        );
        assert_eq!(result.balance_changes, vec![]);
    }

    #[test]
    fn test_map_simulation_result_returns_insufficient_balance_warning() {
        let message = "{\"InstructionError\":[2,{\"Custom\":1}]}";
        let simulation = |logs: Vec<String>| SimulateTransactionResult {
            err: Some(serde_json::json!({"InstructionError":[2, {"Custom": 1}]})),
            pre_balances: vec![1177263],
            post_balances: vec![1151263],
            pre_token_balances: None,
            post_token_balances: None,
            units_consumed: None,
            logs,
        };

        let result = map_simulation_result(&[], &HashSet::new(), simulation(vec!["Transfer: insufficient lamports 1151263, need 1488440".to_string()]));
        assert_eq!(
            result.warnings,
            vec![SimulationWarning::insufficient_balance(
                message,
                Some(SimulationBalanceRequirement {
                    required: BigInt::from(1514440),
                    available: BigInt::from(1177263),
                })
            )]
        );
        assert_eq!(result.balance_changes, vec![]);

        let result = map_simulation_result(&[], &HashSet::new(), simulation(vec![]));
        assert_eq!(result.warnings, vec![SimulationWarning::insufficient_balance(message, None)]);
    }
}
