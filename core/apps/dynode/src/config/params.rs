use serde::Deserialize;
use serde_json::{Map, Value};
use url::form_urlencoded;

use super::format::{Formats, format_name};

const ANY_VALUE: &str = "*";

#[derive(Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct ParamsPattern(Value);

impl ParamsPattern {
    pub fn matches(&self, params: &Value, formats: &Formats) -> bool {
        params.is_null() || value_matches(&self.0, params, formats)
    }

    pub fn matches_request(&self, query: Option<&str>, body: &[u8], formats: &Formats) -> bool {
        let Value::Object(allowed) = &self.0 else {
            return false;
        };
        let Some(body) = body_params(body) else {
            return false;
        };
        query
            .into_iter()
            .flat_map(|query| form_urlencoded::parse(query.as_bytes()))
            .map(|(name, value)| (name.into_owned(), Value::String(value.into_owned())))
            .chain(body)
            .all(|(name, value)| allowed.get(&name).is_some_and(|pattern| value_matches(pattern, &value, formats)))
    }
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

fn value_matches(pattern: &Value, value: &Value, formats: &Formats) -> bool {
    match (pattern, value) {
        (Value::String(any), _) if any == ANY_VALUE => true,
        (Value::String(pattern), Value::String(value)) if let Some(name) = format_name(pattern) => formats.matches(name, value),
        (Value::Object(allowed), Value::Object(values)) => values.iter().all(|(name, value)| allowed.get(name).is_some_and(|pattern| value_matches(pattern, value, formats))),
        (Value::Array(allowed), Value::Array(values)) => values.len() <= allowed.len() && values.iter().zip(allowed).all(|(value, pattern)| value_matches(pattern, value, formats)),
        (Value::Bool(_) | Value::Number(_) | Value::Null, Value::String(text)) => serde_json::from_str::<Value>(text).is_ok_and(|value| &value == pattern),
        _ => pattern == value,
    }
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
            "transaction_id": { "prefix": "0x", "chars": "hex", "length": 66 },
            "number": { "prefix": "0x", "chars": "hex", "length": "3-66" },
            "data": { "prefix": "0x", "chars": "hex" }
        }))
        .unwrap()
    }

    #[test]
    fn test_format_values_check_each_param() {
        let formats = evm_formats();
        let receipt = pattern(json!(["{transaction_id}"]));
        let balance = pattern(json!(["{address}", "latest"]));

        assert!(receipt.matches(&json!([HASH]), &formats));
        assert!(!receipt.matches(&json!(["mvp-fantom-4E84D2BC-2ADF-4AAA-8DDD-69B959EF9551"]), &formats));
        assert!(!receipt.matches(&json!([HASH, "latest"]), &formats));
        assert!(!receipt.matches(&json!([HASH]), Formats::none()));
        assert!(balance.matches(&json!([ADDRESS, "latest"]), &formats));
        assert!(!balance.matches(&json!([ADDRESS, "pending"]), &formats));
        assert!(!balance.matches(&json!([ADDRESS, 26]), &formats));
        assert!(!balance.matches(&json!([HASH, "latest"]), &formats));
    }

    #[test]
    fn test_format_values_inside_objects() {
        let formats = evm_formats();
        let call = pattern(json!([{ "to": "{address}", "value": "{number}", "data": "{data}" }, "latest", "*"]));

        assert!(call.matches(&json!([{ "to": ADDRESS, "data": "0x" }, "latest", { ADDRESS: { "balance": "0x2a" } }]), &formats));
        assert!(!call.matches(&json!([{ "to": ADDRESS, "input": "0xabcd" }, "latest"]), &formats));
        assert!(!call.matches(&json!([{ "to": HASH }, "latest"]), &formats));
    }

    #[test]
    fn test_positional_params_match_by_position() {
        let ledger = pattern(json!([{"ledger_index": "validated"}]));

        assert!(ledger.matches(&json!([{"ledger_index": "validated"}]), Formats::none()));
        assert!(ledger.matches(&json!([{}]), Formats::none()));
        assert!(ledger.matches(&json!([]), Formats::none()));
        assert!(ledger.matches(&Value::Null, Formats::none()));
        assert!(!ledger.matches(&json!([{"ledger_index": 100, "transactions": true, "expand": true}]), Formats::none()));
        assert!(!ledger.matches(&json!([{"ledger_index": "validated", "transactions": true}]), Formats::none()));
        assert!(!ledger.matches(&json!([{"ledger_index": "validated"}, {}]), Formats::none()));
        assert!(!ledger.matches(&json!({"ledger_index": "validated"}), Formats::none()));
    }

    #[test]
    fn test_any_value_matches_whole_subtree() {
        let accounts = pattern(json!(["Stake11111111111111111111111111111111111111", "*"]));

        assert!(accounts.matches(
            &json!(["Stake11111111111111111111111111111111111111", {"encoding": "jsonParsed", "filters": [{"memcmp": {"offset": 12, "bytes": "a"}}]}]),
            Formats::none()
        ));
        assert!(accounts.matches(&json!(["Stake11111111111111111111111111111111111111"]), Formats::none()));
        assert!(!accounts.matches(&json!(["TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA", {}]), Formats::none()));
    }

    #[test]
    fn test_request_params_check_every_query_pair_and_body_key() {
        let block = pattern(json!({"id_or_num": "*", "detail": false}));

        assert!(block.matches_request(Some("id_or_num=1&detail=false"), b"", Formats::none()));
        assert!(block.matches_request(None, br#"{"id_or_num": 1, "detail": false}"#, Formats::none()));
        assert!(!block.matches_request(Some("detail=false&detail=true"), b"", Formats::none()));
        assert!(!block.matches_request(Some("detail=false"), br#"{"detail": true}"#, Formats::none()));
        assert!(!block.matches_request(None, b"[]", Formats::none()));
        assert!(!pattern(json!([])).matches_request(None, b"", Formats::none()));
    }
}
