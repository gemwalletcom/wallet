use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};
use std::time::Duration;

use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use serde_serializers::duration;

use crate::check::{Failure, FailureReason};

const PRESENT: &str = "present";

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Expectations {
    status: Vec<u16>,
    #[serde(deserialize_with = "duration::deserialize_option")]
    latency: Option<Duration>,
    body: BTreeMap<String, Rule>,
}

impl Default for Expectations {
    fn default() -> Self {
        Self {
            status: vec![200],
            latency: None,
            body: BTreeMap::new(),
        }
    }
}

#[derive(Debug, PartialEq)]
enum Rule {
    Present,
    Range(Range),
    Includes(Includes),
    Equals(Value),
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Includes {
    includes: Vec<Value>,
}

#[derive(Debug, Default, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Range {
    min: Option<f64>,
    max: Option<f64>,
}

impl<'de> Deserialize<'de> for Rule {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Value::deserialize(deserializer)? {
            Value::String(text) if text == PRESENT => Ok(Self::Present),
            Value::Object(fields) if fields.contains_key("includes") => serde_json::from_value(fields.into()).map(Self::Includes).map_err(D::Error::custom),
            range @ Value::Object(_) => serde_json::from_value(range).map(Self::Range).map_err(D::Error::custom),
            value => Ok(Self::Equals(value)),
        }
    }
}

impl Expectations {
    pub(crate) fn check(&self, status: Option<u16>, body: &Value, latency: Duration) -> Result<(), Failure> {
        if let Some(status) = status.filter(|status| !self.status.contains(status)) {
            return Err(Failure::new(FailureReason::Status, format!("status is {status}, expected {:?}", self.status)));
        }
        for (path, rule) in &self.body {
            let value = find(body, path)?;
            if let Some(problem) = rule.problem(value) {
                return Err(Failure::new(FailureReason::Body, format!("{} {problem}", label(path))));
            }
        }
        match self.latency {
            Some(limit) if latency > limit => Err(Failure::new(FailureReason::Latency, format!("took {latency:.1?}, limit {limit:?}"))),
            Some(_) | None => Ok(()),
        }
    }
}

pub(crate) fn find<'a>(body: &'a Value, path: &str) -> Result<&'a Value, Failure> {
    body.pointer(path).filter(|value| !value.is_null()).ok_or_else(|| Failure::new(FailureReason::Body, format!("{} is missing", label(path))))
}

pub(crate) fn find_number(body: &Value, path: &str) -> Result<f64, Failure> {
    let value = find(body, path)?;
    number(value).ok_or_else(|| Failure::new(FailureReason::Body, format!("{} is {value}, expected a number", label(path))))
}

fn label(path: &str) -> &str {
    if path.is_empty() { "body" } else { path }
}

impl Rule {
    fn problem(&self, value: &Value) -> Option<String> {
        let is_expected = match self {
            Self::Present => !is_empty(value),
            Self::Range(range) => range.contains(value),
            Self::Includes(Includes { includes }) => return includes.iter().find(|item| !includes_item(value, item)).map(|item| format!("does not include {item}")),
            Self::Equals(expected) => value == expected,
        };
        (!is_expected).then(|| format!("is {value}, expected {self}"))
    }
}

impl Display for Rule {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Present => f.write_str("a value"),
            Self::Range(range) => range.fmt(f),
            Self::Includes(Includes { includes }) => write!(f, "with {}", includes.iter().map(Value::to_string).collect::<Vec<_>>().join(" and ")),
            Self::Equals(expected) => expected.fmt(f),
        }
    }
}

impl Display for Expectations {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let status = (self.status != [200] || self.body.is_empty()).then(|| format!("status {:?}", self.status));
        let body = self.body.iter().map(|(path, rule)| format!("{} {rule}", label(path)));
        let latency = self.latency.map(|limit| format!("latency at most {limit:?}"));
        f.write_str(&status.into_iter().chain(body).chain(latency).collect::<Vec<_>>().join(", "))
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        _ => false,
    }
}

fn includes_item(list: &Value, item: &Value) -> bool {
    list.as_array().is_some_and(|values| {
        values.iter().any(|value| match item {
            Value::Object(fields) => fields.iter().all(|(name, field)| value.get(name) == Some(field)),
            item => value == item,
        })
    })
}

impl Range {
    fn contains(&self, value: &Value) -> bool {
        number(value).is_some_and(|number| self.min.is_none_or(|min| number >= min) && self.max.is_none_or(|max| number <= max))
    }
}

impl Display for Range {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match (self.min, self.max) {
            (Some(min), Some(max)) => write!(f, "{min} to {max}"),
            (Some(min), None) => write!(f, "at least {min}"),
            (None, Some(max)) => write!(f, "at most {max}"),
            (None, None) => f.write_str("a number"),
        }
    }
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(number) => number.as_f64(),
        Value::String(text) => match text.strip_prefix("0x") {
            Some(digits) => u64::from_str_radix(digits, 16).ok().map(|number| number as f64),
            None => text.parse().ok(),
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_check() {
        let expectations: Expectations = serde_json::from_value(json!({
            "status": [200, 201],
            "latency": "5s",
            "body": { "/result": "present", "/errors": [], "/age": { "max": 300 }, "/items/0/id": 7, "/chains": { "includes": [{ "halted": false, "name": "eth" }] } },
        }))
        .unwrap();
        let body = json!({ "result": "0x1", "errors": [], "age": "12.5", "items": [{ "id": 7 }], "chains": [{ "name": "btc", "halted": true }, { "name": "eth", "halted": false, "fee": 2 }] });
        let latency = Duration::from_secs(1);

        assert_eq!(expectations.check(Some(201), &body, latency), Ok(()));
        assert_eq!(expectations.check(None, &body, latency), Ok(()));

        for (status, latency, change, reason, message) in [
            (500, latency, json!({}), FailureReason::Status, "status is 500, expected [200, 201]"),
            (200, Duration::from_secs(6), json!({}), FailureReason::Latency, "took 6.0s, limit 5s"),
            (200, latency, json!({ "result": null }), FailureReason::Body, "/result is missing"),
            (200, latency, json!({ "result": "" }), FailureReason::Body, r#"/result is "", expected a value"#),
            (200, latency, json!({ "errors": ["down"] }), FailureReason::Body, r#"/errors is ["down"], expected []"#),
            (200, latency, json!({ "age": 301 }), FailureReason::Body, "/age is 301, expected at most 300"),
            (200, latency, json!({ "age": "old" }), FailureReason::Body, r#"/age is "old", expected at most 300"#),
            (200, latency, json!({ "items": [] }), FailureReason::Body, "/items/0/id is missing"),
            (
                200,
                latency,
                json!({ "chains": [{ "name": "eth", "halted": true }] }),
                FailureReason::Body,
                r#"/chains does not include {"halted":false,"name":"eth"}"#,
            ),
        ] {
            let mut body = body.clone();
            body.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());

            assert_eq!(expectations.check(Some(status), &body, latency), Err(Failure::new(reason, message)));
        }
    }

    #[test]
    fn test_defaults_to_status_200() {
        let failure = Expectations::default().check(Some(500), &Value::Null, Duration::ZERO).unwrap_err();

        assert_eq!(failure.message, "status is 500, expected [200]");
    }
}
