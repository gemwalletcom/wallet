use crate::models::{Account, Features, GasSchedule, Transaction};
use crate::{ACCOUNT_CREATION_GAS_UNITS, ACCOUNT_RESOURCE_BYTES_OVER_ESTIMATE, DEFAULT_ACCOUNT_RESOURCE_FEATURE, NEW_ACCOUNTS_DEFAULT_TO_FA_STORE_FEATURE, STORAGE_FEE_PER_STATE_BYTE_KEY, STORAGE_FEE_PER_STATE_SLOT_KEY};
use primitives::TransactionLoadMetadata;
use primitives::decode_hex;
use std::error::Error;

pub fn map_transaction_preload(account: &Account) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
    Ok(TransactionLoadMetadata::Aptos {
        sequence: account.sequence_number,
        data: None,
    })
}

pub fn map_simulated_transaction(simulation: Vec<Transaction>) -> Result<Transaction, Box<dyn Error + Sync + Send>> {
    Ok(simulation.into_iter().next().ok_or("No simulation result")?)
}

pub fn map_account_creation_fee(gas_schedule: &GasSchedule, features: &Features) -> Result<Option<u64>, Box<dyn Error + Sync + Send>> {
    let features = decode_hex(&features.features)?;
    let is_enabled = |flag: u64| features.get((flag / 8) as usize).is_some_and(|byte| byte & (1 << (flag % 8)) != 0);
    if !is_enabled(DEFAULT_ACCOUNT_RESOURCE_FEATURE) {
        return Ok(None);
    }
    let parameter = |key: &str| gas_schedule.entries.iter().find(|entry| entry.key == key).map(|entry| entry.val).ok_or_else(|| format!("Missing Aptos gas parameter {key}"));
    let account_fee = parameter(STORAGE_FEE_PER_STATE_SLOT_KEY)? + ACCOUNT_RESOURCE_BYTES_OVER_ESTIMATE * parameter(STORAGE_FEE_PER_STATE_BYTE_KEY)?;
    let accounts = if is_enabled(NEW_ACCOUNTS_DEFAULT_TO_FA_STORE_FEATURE) { 1 } else { 2 };
    Ok(Some(accounts * account_fee))
}

pub fn map_gas_limit(gas_limit: u64, gas_price: u64, account_creation_fee: Option<u64>) -> u64 {
    match account_creation_fee {
        Some(fee) if gas_price > 0 => gas_limit.max(ACCOUNT_CREATION_GAS_UNITS + fee.div_ceil(gas_price)),
        _ => gas_limit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{Account, Resource};

    #[test]
    fn test_map_simulated_transaction() {
        let simulation = |json: &str| serde_json::from_str::<Vec<Transaction>>(json).unwrap();

        assert_eq!(
            map_simulated_transaction(simulation(r#"[{"success":true,"vm_status":"Executed successfully","gas_used":"5075"}]"#))
                .unwrap()
                .simulated_gas()
                .unwrap(),
            5075
        );
        assert_eq!(
            map_simulated_transaction(simulation(r#"[{"success":false,"vm_status":"MAX_GAS_UNITS_BELOW_MIN_TRANSACTION_GAS_UNITS","gas_used":"0"}]"#))
                .unwrap()
                .simulated_gas()
                .unwrap_err()
                .to_string(),
            "MAX_GAS_UNITS_BELOW_MIN_TRANSACTION_GAS_UNITS",
            "a simulation that did not run is an error, not a zero gas limit"
        );
        assert_eq!(map_simulated_transaction(Vec::new()).unwrap_err().to_string(), "No simulation result");
    }

    #[test]
    fn test_map_account_creation_fee() {
        let mainnet_gas_schedule = serde_json::from_str::<Resource<GasSchedule>>(include_str!("../../testdata/gas_schedule.json")).unwrap().data;
        let mainnet_features = serde_json::from_str::<Resource<Features>>(include_str!("../../testdata/features.json")).unwrap().data;
        let both = [DEFAULT_ACCOUNT_RESOURCE_FEATURE, NEW_ACCOUNTS_DEFAULT_TO_FA_STORE_FEATURE];

        assert_eq!(map_account_creation_fee(&mainnet_gas_schedule, &mainnet_features).unwrap(), Some(520_000));
        assert_eq!(
            map_account_creation_fee(&GasSchedule::mock_with_storage_fees(800_000, 100), &Features::mock_with_flags(&both)).unwrap(),
            Some(830_000),
            "follows the on-chain storage fees"
        );
        assert_eq!(
            map_account_creation_fee(&mainnet_gas_schedule, &Features::mock_with_flags(&[DEFAULT_ACCOUNT_RESOURCE_FEATURE])).unwrap(),
            Some(1_040_000),
            "without the fungible store default the node also prices a coin store"
        );
        assert_eq!(
            map_account_creation_fee(&mainnet_gas_schedule, &Features::mock_with_flags(&[NEW_ACCOUNTS_DEFAULT_TO_FA_STORE_FEATURE])).unwrap(),
            None,
            "without default account resources a missing account cannot send at all"
        );
        assert_eq!(
            map_account_creation_fee(&GasSchedule { entries: vec![] }, &Features::mock_with_flags(&both)).unwrap_err().to_string(),
            "Missing Aptos gas parameter txn.storage_fee_per_state_slot"
        );
    }

    #[test]
    fn test_map_gas_limit() {
        assert_eq!(map_gas_limit(5075, 100, None), 5075, "an address with an account signs the simulated gas");
        assert_eq!(map_gas_limit(5075, 100, Some(520_000)), 5210, "the user's first send: the node's bound, not the simulated 5075");
        assert_eq!(map_gas_limit(5075, 150, Some(520_000)), 5075, "simulated gas already covers the bound at a higher price");
        assert_eq!(map_gas_limit(63, 150, Some(520_000)), 3477);
        assert_eq!(map_gas_limit(63, 233, Some(520_000)), 2242, "the bound rounds up");
        assert_eq!(map_gas_limit(10638, 100, Some(520_000)), 10638, "a send that also creates the recipient's store simulates above the bound");
        assert_eq!(map_gas_limit(5075, 0, Some(520_000)), 5075);
    }

    #[test]
    fn test_transaction_preload() {
        let account = Account { sequence_number: 42, ..Account::mock() };

        let result = map_transaction_preload(&account).unwrap();
        match result {
            TransactionLoadMetadata::Aptos { sequence, .. } => assert_eq!(sequence, 42),
            _ => panic!("Expected Aptos metadata"),
        }
    }
}
