use crate::models::{Account, Transaction};
use primitives::TransactionLoadMetadata;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Account;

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
    fn test_transaction_preload() {
        let account = Account { sequence_number: 42, ..Account::mock() };

        let result = map_transaction_preload(&account).unwrap();
        match result {
            TransactionLoadMetadata::Aptos { sequence, .. } => assert_eq!(sequence, 42),
            _ => panic!("Expected Aptos metadata"),
        }
    }
}
