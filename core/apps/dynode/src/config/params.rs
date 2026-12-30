use std::borrow::Cow;

use serde::Deserialize;
use serde_json::{Map, Value};
use url::form_urlencoded;

use super::format::{Formats, format_name};
use super::refusal::{At, Expected, Mismatch};

const ANY_VALUE: &str = "*";

#[derive(Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct ParamsPattern(Value);

impl ParamsPattern {
    pub fn check(&self, params: &Value, formats: &Formats) -> Result<(), Mismatch> {
        if params.is_null() {
            return Ok(());
        }
        check_value(&self.0, params, formats, At::Root("params"))
    }

    pub fn check_request(&self, query: Option<&str>, body: &[u8], formats: &Formats) -> Result<(), Mismatch> {
        let Value::Object(allowed) = &self.0 else {
            return Err(At::Root("params").mismatch(Expected::Object));
        };
        let Some(body) = body_params(body) else {
            return Err(At::Root("body").mismatch(Expected::Object));
        };
        let query_root = At::Root("query");
        for (name, value) in query_pairs(query) {
            check_field(allowed, &name, &Value::String(value.into_owned()), formats, At::Key(&query_root, &name))?;
        }
        let body_root = At::Root("body");
        body.iter().try_for_each(|(name, value)| check_field(allowed, name, value, formats, At::Key(&body_root, name)))
    }
}

pub fn check_required_fields(names: &[String], params: &Value) -> Result<(), Mismatch> {
    let root = At::Root("params");
    let first = At::Index(&root, 0);
    names.iter().try_for_each(|name| {
        let has_value = params.get(0).and_then(|param| param.get(name)).is_some_and(|value| match value {
            Value::Null => false,
            Value::String(text) => !text.is_empty(),
            Value::Array(values) => !values.is_empty(),
            Value::Object(fields) => !fields.is_empty(),
            Value::Bool(_) | Value::Number(_) => true,
        });
        expect(has_value, At::Key(&first, name), || Expected::OneValue)
    })
}

pub fn check_required(names: &[String], query: Option<&str>) -> Result<(), Mismatch> {
    let query_root = At::Root("query");
    names.iter().try_for_each(|name| {
        let mut values = query_pairs(query).filter(|(key, _)| key == name).map(|(_, value)| value);
        let one_value = values.next().is_some_and(|value| !value.is_empty()) && values.next().is_none();
        expect(one_value, At::Key(&query_root, name), || Expected::OneValue)
    })
}

fn query_pairs(query: Option<&str>) -> impl Iterator<Item = (Cow<'_, str>, Cow<'_, str>)> {
    query.into_iter().flat_map(|query| form_urlencoded::parse(query.as_bytes()))
}

fn body_params(body: &[u8]) -> Option<Map<String, Value>> {
    if body.iter().all(u8::is_ascii_whitespace) {
        return Some(Map::new());
    }
    match serde_json::from_slice(body).ok()? {
        Value::Object(params) => Some(params),
        _ => None,
    }
}

fn check_field(allowed: &Map<String, Value>, name: &str, value: &Value, formats: &Formats, at: At) -> Result<(), Mismatch> {
    match allowed.get(name) {
        Some(pattern) => check_value(pattern, value, formats, at),
        None => Err(at.mismatch(Expected::Absent)),
    }
}

fn check_value(pattern: &Value, value: &Value, formats: &Formats, at: At) -> Result<(), Mismatch> {
    match (pattern, value) {
        (Value::String(any), _) if any == ANY_VALUE => Ok(()),
        (Value::String(pattern), value) if let Some(name) = format_name(pattern) => expect(value.as_str().is_some_and(|value| formats.matches(name, value)), at, || Expected::Format(name.to_string())),
        (Value::Object(allowed), Value::Object(values)) => values.iter().try_for_each(|(name, value)| check_field(allowed, name, value, formats, At::Key(&at, name))),
        (Value::Array(allowed), Value::Array(values)) if values.len() > allowed.len() => Err(at.mismatch(Expected::Values(allowed.len()))),
        (Value::Array(allowed), Value::Array(values)) => values.iter().zip(allowed).enumerate().try_for_each(|(index, (value, pattern))| check_value(pattern, value, formats, At::Index(&at, index))),
        (Value::Bool(_) | Value::Number(_) | Value::Null, Value::String(text)) => expect(serde_json::from_str::<Value>(text).is_ok_and(|value| &value == pattern), at, || Expected::pattern(pattern)),
        _ => expect(pattern == value, at, || Expected::pattern(pattern)),
    }
}

fn expect(matches: bool, at: At, expected: impl FnOnce() -> Expected) -> Result<(), Mismatch> {
    if matches { Ok(()) } else { Err(at.mismatch(expected())) }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn pattern(value: Value) -> ParamsPattern {
        serde_json::from_value(value).unwrap()
    }

    const ADDRESS: &str = "0x514bcb1f9aabb904e6106bd1052b66d2706dbbb7";
    const HASH: &str = "0x98dd4d9a586620f84e8066f1b015d663f9c0c94c4e0e02377840c3e6d43e2ad3";

    fn evm_formats() -> Formats {
        serde_json::from_value(json!({
            "address": { "prefix": "0x", "chars": "hex", "length": 42 },
            "hash": { "prefix": "0x", "chars": "hex", "length": 66 },
            "number": { "prefix": "0x", "chars": "hex", "length": "3-66" },
            "data": { "prefix": "0x", "chars": "hex" }
        }))
        .unwrap()
    }

    #[test]
    fn test_format_values_check_each_param() {
        let formats = evm_formats();
        let receipt = pattern(json!(["{hash}"]));
        let balance = pattern(json!(["{address}", "latest"]));

        assert!(receipt.check(&json!([HASH]), &formats).is_ok());
        assert!(receipt.check(&json!(["mvp-fantom-4E84D2BC-2ADF-4AAA-8DDD-69B959EF9551"]), &formats).is_err());
        assert!(receipt.check(&json!([HASH, "latest"]), &formats).is_err());
        assert!(receipt.check(&json!([HASH]), Formats::none()).is_err());
        assert!(balance.check(&json!([ADDRESS, "latest"]), &formats).is_ok());
        assert!(balance.check(&json!([ADDRESS, "pending"]), &formats).is_err());
        assert!(balance.check(&json!([ADDRESS, 26]), &formats).is_err());
        assert!(balance.check(&json!([HASH, "latest"]), &formats).is_err());
    }

    #[test]
    fn test_format_values_inside_objects() {
        let formats = evm_formats();
        let call = pattern(json!([{ "to": "{address}", "value": "{number}", "data": "{data}" }, "latest", "*"]));

        assert!(call.check(&json!([{ "to": ADDRESS, "data": "0x" }, "latest", { ADDRESS: { "balance": "0x2a" } }]), &formats).is_ok());
        assert!(call.check(&json!([{ "to": ADDRESS, "input": "0xabcd" }, "latest"]), &formats).is_err());
        assert!(call.check(&json!([{ "to": HASH }, "latest"]), &formats).is_err());
    }

    #[test]
    fn test_positional_params_match_by_position() {
        let ledger = pattern(json!([{"ledger_index": "validated"}]));

        assert!(ledger.check(&json!([{"ledger_index": "validated"}]), Formats::none()).is_ok());
        assert!(ledger.check(&json!([{}]), Formats::none()).is_ok());
        assert!(ledger.check(&json!([]), Formats::none()).is_ok());
        assert!(ledger.check(&Value::Null, Formats::none()).is_ok());
        assert!(ledger.check(&json!([{"ledger_index": 100, "transactions": true, "expand": true}]), Formats::none()).is_err());
        assert!(ledger.check(&json!([{"ledger_index": "validated", "transactions": true}]), Formats::none()).is_err());
        assert!(ledger.check(&json!([{"ledger_index": "validated"}, {}]), Formats::none()).is_err());
        assert!(ledger.check(&json!({"ledger_index": "validated"}), Formats::none()).is_err());
    }

    #[test]
    fn test_any_value_matches_whole_subtree() {
        let accounts = pattern(json!(["Stake11111111111111111111111111111111111111", "*"]));

        assert!(
            accounts
                .check(
                    &json!(["Stake11111111111111111111111111111111111111", {"encoding": "jsonParsed", "filters": [{"memcmp": {"offset": 12, "bytes": "a"}}]}]),
                    Formats::none()
                )
                .is_ok()
        );
        assert!(accounts.check(&json!(["Stake11111111111111111111111111111111111111"]), Formats::none()).is_ok());
        assert!(accounts.check(&json!(["TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA", {}]), Formats::none()).is_err());
    }

    #[test]
    fn test_request_params_check_every_query_pair_and_body_key() {
        let block = pattern(json!({"id_or_num": "*", "detail": false}));

        assert!(block.check_request(Some("id_or_num=1&detail=false"), b"", Formats::none()).is_ok());
        assert!(block.check_request(None, br#"{"id_or_num": 1, "detail": false}"#, Formats::none()).is_ok());
        assert!(block.check_request(Some("detail=false&detail=true"), b"", Formats::none()).is_err());
        assert!(block.check_request(Some("detail=false"), br#"{"detail": true}"#, Formats::none()).is_err());
        assert!(block.check_request(None, b"[]", Formats::none()).is_err());
        assert!(pattern(json!([])).check_request(None, b"", Formats::none()).is_err());
    }

    #[test]
    fn test_mismatch_names_the_field_and_what_it_expected() {
        let formats = evm_formats();
        let receipt = pattern(json!(["{hash}"]));
        let balance = pattern(json!(["{address}", "latest"]));
        let call = pattern(json!([{ "to": "{address}", "data": "{data}" }, "latest"]));
        let ledger = pattern(json!([{"ledger_index": "validated"}]));
        let block = pattern(json!({"id_or_num": "*", "detail": false}));
        let reason = |result: Result<(), Mismatch>| result.unwrap_err().to_string();

        assert_eq!(reason(receipt.check(&json!(["mvp-fantom-4E84D2BC-2ADF-4AAA-8DDD-69B959EF9551"]), &formats)), "params[0] is not {hash}");
        assert_eq!(reason(receipt.check(&json!([HASH, "latest"]), &formats)), "params has more than 1 value");
        assert_eq!(reason(balance.check(&json!([ADDRESS, "pending"]), &formats)), "params[1] is not latest");
        assert_eq!(reason(call.check(&json!([{ "to": HASH }, "latest"]), &formats)), "params[0].to is not {address}");
        assert_eq!(reason(call.check(&json!([{ "to": ADDRESS, "input": "0xabcd" }, "latest"]), &formats)), "params[0].input is not allowed");
        assert_eq!(reason(call.check(&json!([{ "to": 7 }, "latest"]), &formats)), "params[0].to is not {address}");
        assert_eq!(reason(ledger.check(&json!({"ledger_index": "validated"}), Formats::none())), "params is not a list");
        assert_eq!(reason(block.check_request(Some("detail=false&detail=true"), b"", Formats::none())), "query.detail is not false");
        assert_eq!(reason(block.check_request(Some("abandon ability=1"), b"", Formats::none())), "query.:value is not allowed");
        assert_eq!(reason(block.check_request(None, br#"{"detail": true}"#, Formats::none())), "body.detail is not false");
        assert_eq!(reason(block.check_request(None, b"[]", Formats::none())), "body is not an object");
        assert_eq!(reason(check_required(&["id_or_num".to_string()], Some("detail=false"))), "query.id_or_num must have one value");
    }
}
