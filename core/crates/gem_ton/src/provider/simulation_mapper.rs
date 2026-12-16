use std::collections::HashMap;

use num_bigint::BigInt;
use primitives::{AssetId, Chain, SimulationBalanceChange, SimulationResult, SimulationWarning};
use serde::Deserialize;

use crate::{
    Address,
    models::{
        TRACE_ACTION_JETTON_SWAP, TRACE_ACTION_JETTON_TRANSFER, TraceAction, TransactionDescription,
        simulation::{TonEmulationJettonSwap, TonEmulationJettonTransfer, TonEmulationResponse},
    },
    provider::token_mapper::map_jetton_asset_id,
};

pub(crate) fn map_simulation_result(signer: &Address, response: TonEmulationResponse) -> Result<SimulationResult, serde_json::Error> {
    if let Some(warning) = execution_warning(&response) {
        return Ok(SimulationResult::new(vec![warning], vec![]));
    }

    Ok(SimulationResult {
        balance_changes: map_balance_changes(signer, &response)?,
        ..Default::default()
    })
}

fn map_balance_changes(signer: &Address, response: &TonEmulationResponse) -> Result<Vec<SimulationBalanceChange>, serde_json::Error> {
    let mut deltas = HashMap::new();
    let native_change = response
        .transactions
        .values()
        .filter(|transaction| transaction.account == *signer)
        .fold(BigInt::ZERO, |total, transaction| total + &transaction.account_state_after.balance - &transaction.account_state_before.balance);
    add_balance_change(&mut deltas, AssetId::from_chain(Chain::Ton), native_change);

    for action in &response.actions {
        if action.success != Some(true) {
            continue;
        }
        match action.action_type.as_deref() {
            Some(TRACE_ACTION_JETTON_SWAP) => map_swap_balance_changes(signer, &action_details(action)?, &mut deltas)?,
            Some(TRACE_ACTION_JETTON_TRANSFER) => map_jetton_transfer_balance_change(signer, &action_details(action)?, &mut deltas),
            _ => {}
        }
    }

    let mut balance_changes: Vec<SimulationBalanceChange> = deltas.into_iter().filter(|(_, value)| value != &BigInt::ZERO).map(|(asset_id, value)| SimulationBalanceChange::new(asset_id, value)).collect();
    balance_changes.sort_by_key(|change| change.asset_id.to_string());
    Ok(balance_changes)
}

fn action_details<'a, T: Deserialize<'a>>(action: &'a TraceAction) -> Result<T, serde_json::Error> {
    T::deserialize(action.details.as_ref().ok_or_else(|| serde::de::Error::missing_field("details"))?)
}

fn execution_warning(response: &TonEmulationResponse) -> Option<SimulationWarning> {
    if response.transactions.values().filter_map(|transaction| transaction.description.as_ref()).any(TransactionDescription::fails) {
        return Some(SimulationWarning::execution_error("TON transaction failed"));
    }
    response.actions.iter().any(|action| action.success == Some(false)).then(|| SimulationWarning::execution_error("TON action failed"))
}


fn map_swap_balance_changes(signer: &Address, details: &TonEmulationJettonSwap, deltas: &mut HashMap<AssetId, BigInt>) -> Result<(), serde_json::Error> {
    if details.sender != *signer {
        return Ok(());
    }
    if let Some(asset) = &details.asset_in {
        add_jetton_balance_change(deltas, asset, -&details.dex_incoming_transfer.amount);
    }
    if let Some(asset) = &details.asset_out {
        let destination = details.dex_outgoing_transfer.destination.as_ref().ok_or_else(|| serde::de::Error::missing_field("destination"))?;
        if destination == signer {
            add_jetton_balance_change(deltas, asset, details.dex_outgoing_transfer.amount.clone());
        }
    }
    Ok(())
}

fn map_jetton_transfer_balance_change(signer: &Address, details: &TonEmulationJettonTransfer, deltas: &mut HashMap<AssetId, BigInt>) {
    let value = match (details.sender == *signer, details.receiver == *signer) {
        (true, false) => -&details.amount,
        (false, true) => details.amount.clone(),
        _ => return,
    };
    add_jetton_balance_change(deltas, &details.asset, value);
}

fn add_jetton_balance_change(deltas: &mut HashMap<AssetId, BigInt>, master: &Address, value: BigInt) {
    let asset_id = map_jetton_asset_id(master);
    if asset_id.is_token() {
        add_balance_change(deltas, asset_id, value);
    }
}

fn add_balance_change(deltas: &mut HashMap<AssetId, BigInt>, asset_id: AssetId, value: BigInt) {
    *deltas.entry(asset_id).or_default() += value;
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::asset_constants::TON_USDT_ASSET_ID;
    use serde_json::Value;

    #[test]
    fn test_map_simulation_result_surfaces_execution_failure() {
        let response = serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_failed_response.json")).unwrap();

        let result = map_simulation_result(&Address::parse("0:DD05C90DD291FA044F00C944F9E67A5E951C1AEE59294E6E2721604532C6310C").unwrap(), response).unwrap();

        assert_eq!(result.warnings, vec![SimulationWarning::execution_error("TON action failed")]);
        assert!(result.balance_changes.is_empty());
    }

    #[test]
    fn test_map_simulation_result_surfaces_a_failing_transaction() {
        let mut response: Value = serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_dedust_response.json")).unwrap();
        let transaction = response["transactions"].as_object_mut().unwrap().values_mut().next().unwrap();
        transaction["description"]["compute_ph"]["exit_code"] = Value::from(33);

        let result = map_simulation_result(&Address::parse("0:33A14A5A9406979D59B9328898591660B8B1736342B11632EFDCC911AB9057CF").unwrap(), serde_json::from_value(response).unwrap()).unwrap();

        assert_eq!(result.warnings, vec![SimulationWarning::execution_error("TON transaction failed")]);
        assert!(result.balance_changes.is_empty());
    }

    #[test]
    fn test_map_simulation_result_stonfi_proxy_ton_leg_is_native() {
        let ton_to_jetton = map_simulation_result(
            &Address::parse("0:741A744C33B4488AC4428248422BB32761A66E6D9BFAE19BD56BB8E033A65450").unwrap(),
            serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_stonfi_ton_to_jetton_response.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            ton_to_jetton.balance_changes,
            vec![
                SimulationBalanceChange::new(AssetId::from_chain(Chain::Ton), BigInt::from(-2015324882)),
                SimulationBalanceChange::new(AssetId::from_token(Chain::Ton, "EQC47093oX5Xhb0xuk2lCr2RhS8rj-vul61u4W2UH5ORmG_O"), BigInt::from(3143543788764u64)),
            ]
        );

        let jetton_to_ton = map_simulation_result(
            &Address::parse("0:D20264841B7356DACF31DBE47A78A894206C6B81E467BD9140130068F8624793").unwrap(),
            serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_stonfi_jetton_to_ton_response.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            jetton_to_ton.balance_changes,
            vec![
                SimulationBalanceChange::new(AssetId::from_chain(Chain::Ton), BigInt::from(10161588385u64)),
                SimulationBalanceChange::new(TON_USDT_ASSET_ID.clone(), BigInt::from(-7840000)),
            ]
        );
    }

    #[test]
    fn test_map_simulation_result_rejects_malformed_balance() {
        let mut response: Value = serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_dedust_response.json")).unwrap();
        response["transactions"]["root"]["account_state_after"]["balance"] = Value::String("invalid".to_string());

        assert!(serde_json::from_value::<TonEmulationResponse>(response).is_err());
    }

    #[test]
    fn test_map_simulation_result_rejects_malformed_swap_details() {
        let mut response: Value = serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_dedust_new_jetton_response.json")).unwrap();
        response["actions"][0]["details"]["dex_outgoing_transfer"]["amount"] = Value::String("invalid".to_string());
        let response = serde_json::from_value(response).unwrap();

        assert!(map_simulation_result(&Address::parse("0:2E3D9FC0E98B10FBCD676C2F81B2DE15902BB10F5A9CE174BA842BB83AEFED16").unwrap(), response).is_err());
    }

    #[test]
    fn test_map_simulation_result_new_jetton_swap_with_transfer_to_uninit_account() {
        let response = serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_dedust_new_jetton_response.json")).unwrap();

        let result = map_simulation_result(&Address::parse("0:2E3D9FC0E98B10FBCD676C2F81B2DE15902BB10F5A9CE174BA842BB83AEFED16").unwrap(), response).unwrap();

        assert!(result.warnings.is_empty());
        assert_eq!(
            result.balance_changes,
            vec![
                SimulationBalanceChange::new(AssetId::from_chain(Chain::Ton), BigInt::from(-307835119i64)),
                SimulationBalanceChange::new(AssetId::from_token(Chain::Ton, "EQAvlWFDxGF2lXm67y4yzC17wYKD9A0guwPkMs1gOsM__NOT"), BigInt::from(975463196446i64)),
            ]
        );
    }

    #[test]
    fn test_map_simulation_result_swap_through_intermediary_counts_received_transfer_once() {
        let response = serde_json::from_str(include_str!("../../testdata/emulate_ton_connect_dedust_intermediary_response.json")).unwrap();

        let result = map_simulation_result(&Address::parse("0:4CDA64F65C26B419728167989295BA3670B90C87050F2DCDE6C01F8CCBD2788E").unwrap(), response).unwrap();

        assert_eq!(result.balance_changes, vec![SimulationBalanceChange::new(TON_USDT_ASSET_ID.clone(), BigInt::from(85771463))]);
    }
}
