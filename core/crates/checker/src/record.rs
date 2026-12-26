use std::collections::{BTreeMap, HashMap};
use std::fmt::{self, Display, Formatter};
use std::time::Duration;

use gem_tracing::human_duration;
use number_formatter::{ValueFormatter, ValueStyle};
use serde::Deserialize;
use serde_json::Value;
use serde_serializers::duration;
use tokio::time::Instant;

use crate::check::{Failure, FailureReason};
use crate::expectation::find_number;

pub type Values = BTreeMap<String, f64>;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    path: String,
    #[serde(default = "default_divide")]
    divide: f64,
    must: Option<Movement>,
}

fn default_divide() -> f64 {
    1.0
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Movement {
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

#[derive(Clone, Copy, Debug)]
struct Reading {
    value: f64,
    at: Instant,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    readings: HashMap<String, Reading>,
}

impl History {
    pub(crate) fn check(&mut self, records: &BTreeMap<String, Record>, values: &Values) -> Result<(), Failure> {
        for (name, value) in values {
            let Some(movement) = records.get(name).and_then(|record| record.must) else { continue };
            let reading = Reading { value: *value, at: Instant::now() };
            let last = self.readings.entry(name.clone()).or_insert(reading);
            let (is_moved, limit, verb) = match movement {
                Movement::Increase(limit) => (reading.value > last.value, limit, "increase"),
                Movement::Change(limit) => (reading.value != last.value, limit, "change"),
            };
            if is_moved {
                *last = reading;
            }
            if reading.at - last.at > limit {
                let last = ValueFormatter::format_f64(ValueStyle::Full, last.value);
                return Err(Failure::new(FailureReason::Stale, format!("{name} did not {verb} from {last} in {}", human_duration(limit))));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tokio::time::advance;

    use super::*;

    fn read(history: &mut History, record: Value, value: Value) -> Result<(), String> {
        let records = BTreeMap::from([("block".to_string(), Record::deserialize(record).unwrap())]);
        let values = records.iter().map(|(name, record)| (name.clone(), record.read(&json!({ "result": value })).unwrap())).collect();
        history.check(&records, &values).map_err(|failure| failure.message)
    }

    #[test]
    fn test_read() {
        let rate = Record::deserialize(json!({ "path": "/amount", "divide": 200 })).unwrap();
        assert_eq!(rate.read(&json!({ "amount": "199.5" })), Ok(0.9975));
        assert_eq!(rate.read(&json!({ "amount": "0x190" })), Ok(2.0));
        assert_eq!(rate.read(&json!({ "amount": "busy" })).unwrap_err().message, r#"/amount is "busy", expected a number"#);
        assert_eq!(rate.read(&json!({})).unwrap_err().message, "/amount is missing");
    }

    #[tokio::test(start_paused = true)]
    async fn test_check_expects_an_increase() {
        let mut history = History::default();
        let record = json!({ "path": "/result", "must": { "increase": "5m" } });

        assert_eq!(read(&mut history, record.clone(), json!("0x9ebaaa")), Ok(()));
        advance(Duration::from_secs(300)).await;
        assert_eq!(read(&mut history, record.clone(), json!("0x9ebaa9")), Ok(()));
        advance(Duration::from_secs(60)).await;
        assert_eq!(read(&mut history, record.clone(), json!("0x9ebaa9")), Err("block did not increase from 10,402,474 in 5m".to_string()));
        assert_eq!(read(&mut history, record, json!("0x9ebaab")), Ok(()));
    }

    #[tokio::test(start_paused = true)]
    async fn test_check_expects_a_change() {
        let mut history = History::default();
        let record = json!({ "path": "/result", "must": { "change": "5m" } });

        assert_eq!(read(&mut history, record.clone(), json!(100)), Ok(()));
        advance(Duration::from_secs(301)).await;
        assert_eq!(read(&mut history, record.clone(), json!(100)), Err("block did not change from 100 in 5m".to_string()));
        assert_eq!(read(&mut history, record, json!(99)), Ok(()));
    }
}
