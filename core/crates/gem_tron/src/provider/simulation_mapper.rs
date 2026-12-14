use num_bigint::BigUint;
use num_traits::Zero;
use primitives::Address as _;
use primitives::{
    Asset, AssetId, Chain, Resource, SimulationBalanceChange, SimulationHeader, SimulationPayloadField, SimulationPayloadFieldDisplay, SimulationPayloadFieldKind, SimulationPayloadValue, SimulationResult, SimulationWarning, TransactionType,
};
use std::time::Duration;

use crate::address::TronAddress;
use crate::models::{TriggerConstantContractResponse, TronRpcError};
use crate::provider::balance_diff::balance_deltas;
use crate::transaction::TronContract;

pub fn map_simulation_result(owner: &TronAddress, response: &TriggerConstantContractResponse, call_value: Option<u64>) -> SimulationResult {
    SimulationResult {
        balance_changes: map_balance_changes(owner, response, call_value),
        ..Default::default()
    }
}

pub fn map_execution_error(error: &TronRpcError) -> SimulationResult {
    let message = error.message.clone().unwrap_or_else(|| error.to_string());
    SimulationResult::new(vec![SimulationWarning::execution_error(message)], vec![])
}

const DEFAULT_DELEGATE_LOCK_BLOCKS: u64 = 86_400;

pub(crate) fn map_stake_simulation(contract: &TronContract, withdrawal: Option<BigUint>) -> Option<SimulationResult> {
    let (value, fields) = match contract {
        TronContract::Transfer { .. } | TronContract::TriggerSmart(_) => return None,
        TronContract::VoteWitness { votes, .. } => (
            Some(votes.iter().map(|vote| BigUint::from(vote.count)).sum::<BigUint>() * BigUint::from(10u64).pow(Asset::from_chain(Chain::Tron).decimals)),
            votes.iter().map(|vote| address_field(SimulationPayloadFieldKind::Validator, vote.address.encode())).collect(),
        ),
        TronContract::FreezeBalanceV2 { frozen_balance, resource, .. } => (Some(BigUint::from(*frozen_balance)), vec![resource_field((*resource).into())]),
        TronContract::UnfreezeBalanceV2 { unfreeze_balance, resource, .. } => (Some(BigUint::from(*unfreeze_balance)), vec![resource_field((*resource).into())]),
        TronContract::DelegateResource {
            receiver,
            balance,
            resource,
            lock,
            lock_period,
            ..
        } => (
            Some(BigUint::from(*balance)),
            [
                Some(address_field(SimulationPayloadFieldKind::Recipient, receiver.encode())),
                Some(resource_field((*resource).into())),
                lock.then(|| lock_time_field(*lock_period)),
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
        TronContract::UnDelegateResource { receiver, balance, resource, .. } => (Some(BigUint::from(*balance)), vec![address_field(SimulationPayloadFieldKind::Recipient, receiver.encode()), resource_field((*resource).into())]),
        TronContract::WithdrawBalance { .. } | TronContract::WithdrawExpireUnfreeze { .. } => (withdrawal, vec![]),
    };
    Some(SimulationResult {
        payload: [action_field(contract)].into_iter().chain(fields).collect(),
        header: value.map(|value| SimulationHeader {
            asset_id: AssetId::from_chain(Chain::Tron),
            value: Some(value),
            is_unlimited: false,
        }),
        ..SimulationResult::default()
    })
}

fn action_field(contract: &TronContract) -> SimulationPayloadField {
    match stake_transaction_type(contract) {
        Some(transaction_type) => SimulationPayloadField::standard(SimulationPayloadFieldKind::Action, SimulationPayloadValue::Action(transaction_type), SimulationPayloadFieldDisplay::Primary),
        None => SimulationPayloadField::standard(SimulationPayloadFieldKind::Method, SimulationPayloadValue::text(contract.kind().to_string()), SimulationPayloadFieldDisplay::Primary),
    }
}

fn stake_transaction_type(contract: &TronContract) -> Option<TransactionType> {
    match contract {
        TronContract::VoteWitness { .. } => Some(TransactionType::StakeDelegate),
        TronContract::FreezeBalanceV2 { .. } => Some(TransactionType::StakeFreeze),
        TronContract::UnfreezeBalanceV2 { .. } => Some(TransactionType::StakeUnfreeze),
        TronContract::WithdrawBalance { .. } => Some(TransactionType::StakeRewards),
        TronContract::WithdrawExpireUnfreeze { .. } => Some(TransactionType::StakeWithdraw),
        TronContract::Transfer { .. } | TronContract::TriggerSmart(_) | TronContract::DelegateResource { .. } | TronContract::UnDelegateResource { .. } => None,
    }
}

fn address_field(kind: SimulationPayloadFieldKind, address: String) -> SimulationPayloadField {
    SimulationPayloadField::standard(kind, SimulationPayloadValue::address(address), SimulationPayloadFieldDisplay::Primary)
}

fn resource_field(resource: Resource) -> SimulationPayloadField {
    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(resource), SimulationPayloadFieldDisplay::Primary)
}

fn lock_time_field(lock_period: u64) -> SimulationPayloadField {
    let blocks = if lock_period == 0 { DEFAULT_DELEGATE_LOCK_BLOCKS } else { lock_period };
    let seconds = blocks.saturating_mul(u64::from(Chain::Tron.block_time()) / 1_000);
    SimulationPayloadField::standard(SimulationPayloadFieldKind::LockTime, SimulationPayloadValue::Duration(Duration::from_secs(seconds)), SimulationPayloadFieldDisplay::Primary)
}

fn map_balance_changes(owner: &TronAddress, response: &TriggerConstantContractResponse, call_value: Option<u64>) -> Vec<SimulationBalanceChange> {
    let mut changes: Vec<SimulationBalanceChange> = balance_deltas(owner, call_value, response.logs.as_deref().unwrap_or_default(), &response.internal_transactions)
        .into_iter()
        .filter(|(_, delta)| !delta.is_zero())
        .map(|(token, delta)| SimulationBalanceChange::new(AssetId::from(Chain::Tron, token), delta))
        .collect();
    changes.sort_by_key(|change| change.asset_id.to_string());
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transaction::TronTriggerSmartContract;
    use crate::transaction::decode_wallet_connect_single_contract;
    use num_bigint::BigInt;

    fn fixture_contract(transaction: &serde_json::Value) -> TronContract {
        decode_wallet_connect_single_contract(&serde_json::json!({ "transaction": transaction }).to_string()).unwrap().unwrap()
    }

    fn delegation_contract(name: &str) -> TronContract {
        let fixtures: Vec<serde_json::Value> = serde_json::from_str(include_str!("../../testdata/wallet_connect_resource_delegation.json")).unwrap();
        fixture_contract(&fixtures.into_iter().find(|fixture| fixture["name"] == name).unwrap()["transaction"])
    }

    #[test]
    fn test_map_stake_simulation() {
        const RECEIVER: &str = "THTR75o8xXAgCTQqpiot2AFRAjvW1tSbVV";
        let primary = SimulationPayloadFieldDisplay::Primary;
        let cases = [
            (
                delegation_contract("delegate_energy"),
                None,
                Some(2_000_000u64),
                vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Method, SimulationPayloadValue::text("DelegateResourceContract"), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Recipient, SimulationPayloadValue::address(RECEIVER), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Energy), primary.clone()),
                ],
            ),
            (
                delegation_contract("delegate_energy_locked"),
                None,
                Some(2_000_000),
                vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Method, SimulationPayloadValue::text("DelegateResourceContract"), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Recipient, SimulationPayloadValue::address(RECEIVER), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Energy), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::LockTime, SimulationPayloadValue::Duration(Duration::from_secs(86400)), primary.clone()),
                ],
            ),
            (
                delegation_contract("delegate_energy_default_lock"),
                None,
                Some(2_000_000),
                vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Method, SimulationPayloadValue::text("DelegateResourceContract"), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Recipient, SimulationPayloadValue::address(RECEIVER), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Energy), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::LockTime, SimulationPayloadValue::Duration(Duration::from_secs(259200)), primary.clone()),
                ],
            ),
            (
                delegation_contract("undelegate_bandwidth"),
                None,
                Some(2_000_000),
                vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Method, SimulationPayloadValue::text("UnDelegateResourceContract"), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Recipient, SimulationPayloadValue::address(RECEIVER), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Bandwidth), primary.clone()),
                ],
            ),
            (
                fixture_contract(&serde_json::from_str(include_str!("../../testdata/transaction_stake.json")).unwrap()),
                None,
                Some(2_125_000_000),
                vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Action, SimulationPayloadValue::Action(TransactionType::StakeDelegate), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Validator, SimulationPayloadValue::address("TJvaAeFb8Lykt9RQcVyyTFN2iDvGMuyD4M"), primary.clone()),
                ],
            ),
            (
                fixture_contract(&serde_json::from_str(include_str!("../../testdata/transaction_freeze_energy.json")).unwrap()),
                None,
                Some(10_000_000),
                vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Action, SimulationPayloadValue::Action(TransactionType::StakeFreeze), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Energy), primary.clone()),
                ],
            ),
            (
                fixture_contract(&serde_json::from_str(include_str!("../../testdata/transaction_unfreeze.json")).unwrap()),
                None,
                Some(100_000_000),
                vec![
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Action, SimulationPayloadValue::Action(TransactionType::StakeUnfreeze), primary.clone()),
                    SimulationPayloadField::standard(SimulationPayloadFieldKind::Resource, SimulationPayloadValue::Resource(Resource::Bandwidth), primary.clone()),
                ],
            ),
            (
                TronContract::WithdrawBalance { owner: TronAddress::mock() },
                Some(7_000_000u64),
                Some(7_000_000),
                vec![SimulationPayloadField::standard(
                    SimulationPayloadFieldKind::Action,
                    SimulationPayloadValue::Action(TransactionType::StakeRewards),
                    primary.clone(),
                )],
            ),
            (
                TronContract::WithdrawBalance { owner: TronAddress::mock() },
                None,
                None,
                vec![SimulationPayloadField::standard(
                    SimulationPayloadFieldKind::Action,
                    SimulationPayloadValue::Action(TransactionType::StakeRewards),
                    primary.clone(),
                )],
            ),
            (
                TronContract::WithdrawExpireUnfreeze { owner: TronAddress::mock() },
                Some(8_000_000),
                Some(8_000_000),
                vec![SimulationPayloadField::standard(SimulationPayloadFieldKind::Action, SimulationPayloadValue::Action(TransactionType::StakeWithdraw), primary)],
            ),
        ];
        for (contract, withdrawal, value, payload) in cases {
            assert_eq!(
                map_stake_simulation(&contract, withdrawal.map(BigUint::from)),
                Some(SimulationResult {
                    payload,
                    header: value.map(|value| SimulationHeader {
                        asset_id: AssetId::from_chain(Chain::Tron),
                        value: Some(BigUint::from(value)),
                        is_unlimited: false,
                    }),
                    ..SimulationResult::default()
                }),
                "{:?}",
                contract.kind()
            );
        }

        assert_eq!(
            map_stake_simulation(
                &TronContract::Transfer {
                    owner: TronAddress::mock(),
                    to: TronAddress::mock(),
                    amount: 1
                },
                None
            ),
            None
        );
        assert_eq!(
            map_stake_simulation(
                &TronContract::TriggerSmart(TronTriggerSmartContract {
                    owner: TronAddress::mock(),
                    contract: TronAddress::mock(),
                    data: vec![],
                    call_value: None,
                    call_token_value: None,
                    token_id: None,
                }),
                None
            ),
            None
        );
    }

    #[test]
    fn test_map_simulation_result_swap_with_logs() {
        let response: TriggerConstantContractResponse = serde_json::from_str(include_str!("../../testdata/trigger_constant_contract_swap_with_logs.json")).unwrap();

        let result = map_simulation_result(&TronAddress::mock(), &response, Some(1_000_000));

        assert!(result.warnings.is_empty());
        let output_token = TronAddress::from_hex("4e4bee11cea0070f957b98fd8cf4138ef3295e0e").unwrap().encode();
        assert_eq!(
            result.balance_changes,
            vec![
                SimulationBalanceChange::new(AssetId::from_chain(Chain::Tron), BigInt::from(-1_000_000)),
                SimulationBalanceChange::new(AssetId::from_token(Chain::Tron, &output_token), BigInt::from(329_114)),
            ]
        );
    }

    #[test]
    fn test_map_simulation_result_swap_to_trx_paid_by_internal_transaction() {
        let response: TriggerConstantContractResponse = serde_json::from_str(include_str!("../../testdata/trigger_constant_contract_swap_to_trx.json")).unwrap();
        let owner = TronAddress::from_hex_or_base58("41f3f5ee71405bf6635825d9dca5629e5a5c10cded").unwrap();

        let result = map_simulation_result(&owner, &response, None);

        assert_eq!(
            result.balance_changes,
            vec![
                SimulationBalanceChange::new(AssetId::from_chain(Chain::Tron), BigInt::from(672_286_436)),
                SimulationBalanceChange::new(AssetId::from_token(Chain::Tron, "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"), BigInt::from(-200_000_000)),
            ]
        );
    }

    #[test]
    fn test_map_execution_error() {
        let response: TriggerConstantContractResponse = serde_json::from_str(include_str!("../../testdata/trigger_constant_contract_reverted.json")).unwrap();

        let result = map_execution_error(&response.check_result().unwrap_err());

        assert_eq!(result.warnings, vec![SimulationWarning::execution_error("REVERT opcode executed")]);
        assert!(result.balance_changes.is_empty());
    }
}
