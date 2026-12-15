use crate::models::{Account, GasEstimate, GasSchedule, Transaction};
use crate::{ACCOUNT_CREATION_GAS_UNITS, ACCOUNT_RESOURCE_BYTES_OVER_ESTIMATE, STORAGE_FEE_PER_STATE_BYTE_KEY, STORAGE_FEE_PER_STATE_SLOT_KEY};
use num_bigint::BigInt;
use primitives::{AssetId, Chain, GasPriceType, TransactionFee, TransactionLoadMetadata};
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

pub fn map_account_creation_fee(gas_schedule: &GasSchedule) -> Result<u64, Box<dyn Error + Sync + Send>> {
    let parameter = |key: &str| gas_schedule.entries.iter().find(|entry| entry.key == key).map(|entry| entry.val).ok_or_else(|| format!("Missing Aptos gas parameter {key}"));
    Ok(parameter(STORAGE_FEE_PER_STATE_SLOT_KEY)? + ACCOUNT_RESOURCE_BYTES_OVER_ESTIMATE * parameter(STORAGE_FEE_PER_STATE_BYTE_KEY)?)
}

pub fn map_gas_limit(gas_limit: u64, gas_price: u64, account_creation_fee: Option<u64>) -> u64 {
    match account_creation_fee {
        Some(fee) if gas_price > 0 => gas_limit.max(ACCOUNT_CREATION_GAS_UNITS + fee.div_ceil(gas_price)),
        _ => gas_limit,
    }
}

pub fn map_transaction_fee(gas: GasEstimate, gas_price: &GasPriceType, account_creation_fee: Option<u64>) -> Result<TransactionFee, Box<dyn Error + Sync + Send>> {
    let gas_limit = map_gas_limit(gas.units(), gas_price.gas_price_u64()?, account_creation_fee);
    let charged = match gas {
        GasEstimate::Exact(units) => units,
        GasEstimate::UpperBound(_) => gas_limit,
    };
    Ok(TransactionFee {
        gas_limit: BigInt::from(gas_limit),
        ..TransactionFee::calculate(charged, gas_price, AssetId::from_chain(Chain::Aptos))
    })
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
        let mainnet = serde_json::from_str::<Resource<GasSchedule>>(include_str!("../../testdata/gas_schedule.json")).unwrap().data;

        assert_eq!(map_account_creation_fee(&mainnet).unwrap(), 520_000);
        assert_eq!(
            map_account_creation_fee(&GasSchedule { entries: vec![] }).unwrap_err().to_string(),
            "Missing Aptos gas parameter txn.storage_fee_per_state_slot"
        );
    }

    #[test]
    fn test_map_gas_limit() {
        assert_eq!(map_gas_limit(5075, 100, None), 5075);
        assert_eq!(map_gas_limit(5075, 100, Some(520_000)), 5210);
        assert_eq!(map_gas_limit(5075, 150, Some(520_000)), 5075);
        assert_eq!(map_gas_limit(63, 233, Some(520_000)), 2242);
        assert_eq!(map_gas_limit(5075, 0, Some(520_000)), 5075);
    }

    #[test]
    fn test_map_transaction_fee() {
        let price = GasPriceType::regular(100);
        let fee = |gas: GasEstimate, account_creation_fee: Option<u64>| {
            let fee = map_transaction_fee(gas, &price, account_creation_fee).unwrap();
            (fee.fee, fee.gas_limit)
        };

        assert_eq!(fee(GasEstimate::Exact(5075), None), (BigInt::from(507_500), BigInt::from(5075)));
        assert_eq!(fee(GasEstimate::Exact(5075), Some(520_000)), (BigInt::from(507_500), BigInt::from(5210)));
        assert_eq!(fee(GasEstimate::UpperBound(5075), None), (BigInt::from(507_500), BigInt::from(5075)));
        assert_eq!(fee(GasEstimate::UpperBound(5075), Some(520_000)), (BigInt::from(521_000), BigInt::from(5210)));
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
