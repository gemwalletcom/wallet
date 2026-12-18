use gem_evm::ethereum_address_checksum_or_original;
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use serde_json::Value;
use serde_serializers::deserialize_f64_from_str;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub coin: String,
    pub token: u32,
    pub total: String,
    pub hold: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Balances {
    #[serde(deserialize_with = "deserialize_spot_balances")]
    pub balances: Vec<Balance>,
    #[serde(default)]
    pub token_to_available_after_maintenance: Vec<(u32, String)>,
}

fn deserialize_spot_balances<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Balance>, D::Error> {
    Vec::<Value>::deserialize(deserializer)?
        .into_iter()
        .filter(|row| row.get("token").is_some())
        .map(|row| Balance::deserialize(row).map_err(D::Error::custom))
        .collect()
}

impl Balances {
    pub fn available_after_maintenance(&self, token: u32) -> Option<&str> {
        self.token_to_available_after_maintenance.iter().find(|(index, _)| *index == token).map(|(_, amount)| amount.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StakeBalance {
    pub delegated: String,
    pub undelegated: String,
    pub total_pending_withdrawal: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DelegationBalance {
    pub validator: String,
    pub amount: String,
    pub locked_until_timestamp: u64,
}

impl DelegationBalance {
    pub fn validator_address(&self) -> String {
        ethereum_address_checksum_or_original(&self.validator)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Validator {
    pub validator: String,
    pub name: String,
    #[serde(deserialize_with = "deserialize_f64_from_str")]
    pub commission: f64,
    pub is_active: bool,
    pub stats: Vec<(String, ValidatorStats)>,
}

impl Validator {
    pub fn validator_address(&self) -> String {
        ethereum_address_checksum_or_original(&self.validator)
    }
}

impl Validator {
    pub fn predicted_apr(&self) -> Option<f64> {
        self.stats.iter().map(|(_, stat)| stat.predicted_apr).max_by(f64::total_cmp).map(|apr| apr * 100.0)
    }

    pub fn max_apr(validators: &[Validator]) -> f64 {
        validators.iter().filter(|x| x.is_active).filter_map(Validator::predicted_apr).fold(0.0, f64::max)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidatorStats {
    #[serde(deserialize_with = "deserialize_f64_from_str")]
    pub predicted_apr: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_balances_skip_outcome_token_rows() {
        let balances: Balances = serde_json::from_slice(include_bytes!("../../testdata/spot_clearinghouse_state_outcome_tokens.json")).unwrap();

        assert_eq!(balances.balances.iter().map(|balance| (balance.coin.as_str(), balance.token)).collect::<Vec<_>>(), vec![("USDC", 0), ("HYPE", 150)]);

        let broken_spot_row = r#"{"balances":[{"coin":"USDC","token":0,"total":"1.0"}]}"#;
        assert!(serde_json::from_str::<Balances>(broken_spot_row).is_err(), "only rows without a token are skipped, a broken spot row still fails");
    }
}
