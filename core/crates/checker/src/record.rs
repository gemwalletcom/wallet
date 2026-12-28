use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};
use std::time::Duration;

use gem_tracing::human_duration;
use serde::Deserialize;
use serde_json::Value;
use serde_serializers::duration;

use crate::check::Failure;
use crate::expectation::find_number;

pub type Values = BTreeMap<String, f64>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    path: String,
    #[serde(default = "default_divide")]
    divide: f64,
    pub(crate) must: Option<Movement>,
}

fn default_divide() -> f64 {
    1.0
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Movement {
    Increase(#[serde(deserialize_with = "duration::deserialize")] Duration),
    Change(#[serde(deserialize_with = "duration::deserialize")] Duration),
}

impl Record {
    pub(crate) fn read(&self, body: &Value) -> Result<f64, Failure> {
        Ok(find_number(body, &self.path)? / self.divide)
    }
}

impl Display for Record {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(&self.path)?;
        match self.must {
            Some(Movement::Increase(limit)) => write!(f, ", which must increase in {}", human_duration(limit)),
            Some(Movement::Change(limit)) => write!(f, ", which must change in {}", human_duration(limit)),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_read() {
        let rate = Record::deserialize(json!({ "path": "/amount", "divide": 200 })).unwrap();
        assert_eq!(rate.read(&json!({ "amount": "199.5" })), Ok(0.9975));
        assert_eq!(rate.read(&json!({ "amount": "0x190" })), Ok(2.0));
        assert_eq!(rate.read(&json!({ "amount": "busy" })).unwrap_err().message, r#"/amount is "busy", expected a number"#);
        assert_eq!(rate.read(&json!({})).unwrap_err().message, "/amount is missing");
    }
}
