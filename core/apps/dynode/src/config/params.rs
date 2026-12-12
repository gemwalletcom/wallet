use serde::Deserialize;
use serde_json::{Map, Value};
use url::form_urlencoded;

const ANY_VALUE: &str = "*";

#[derive(Debug, Clone, Deserialize)]
#[serde(transparent)]
pub struct ParamsPattern(Value);

impl ParamsPattern {
    pub fn matches(&self, params: &Value) -> bool {
        params.is_null() || value_matches(&self.0, params)
    }

    pub fn matches_request(&self, query: Option<&str>, body: &[u8]) -> bool {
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
            .all(|(name, value)| allowed.get(&name).is_some_and(|pattern| value_matches(pattern, &value)))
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

fn value_matches(pattern: &Value, value: &Value) -> bool {
    match (pattern, value) {
        (Value::String(any), _) if any == ANY_VALUE => true,
        (Value::Object(allowed), Value::Object(values)) => values.iter().all(|(name, value)| allowed.get(name).is_some_and(|pattern| value_matches(pattern, value))),
        (Value::Array(allowed), Value::Array(values)) => values.len() <= allowed.len() && values.iter().zip(allowed).all(|(value, pattern)| value_matches(pattern, value)),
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

    #[test]
    fn test_positional_params_match_by_position() {
        let ledger = pattern(json!([{"ledger_index": "validated"}]));

        assert!(ledger.matches(&json!([{"ledger_index": "validated"}])));
        assert!(ledger.matches(&json!([{}])));
        assert!(ledger.matches(&json!([])));
        assert!(ledger.matches(&Value::Null));
        assert!(!ledger.matches(&json!([{"ledger_index": 100, "transactions": true, "expand": true}])));
        assert!(!ledger.matches(&json!([{"ledger_index": "validated", "transactions": true}])));
        assert!(!ledger.matches(&json!([{"ledger_index": "validated"}, {}])));
        assert!(!ledger.matches(&json!({"ledger_index": "validated"})));
    }

    #[test]
    fn test_any_value_matches_whole_subtree() {
        let accounts = pattern(json!(["Stake11111111111111111111111111111111111111", "*"]));

        assert!(accounts.matches(&json!(["Stake11111111111111111111111111111111111111", {"encoding": "jsonParsed", "filters": [{"memcmp": {"offset": 12, "bytes": "a"}}]}])));
        assert!(accounts.matches(&json!(["Stake11111111111111111111111111111111111111"])));
        assert!(!accounts.matches(&json!(["TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA", {}])));
    }

    #[test]
    fn test_request_params_check_every_query_pair_and_body_key() {
        let block = pattern(json!({"id_or_num": "*", "detail": false}));

        assert!(block.matches_request(Some("id_or_num=1&detail=false"), b""));
        assert!(block.matches_request(None, br#"{"id_or_num": 1, "detail": false}"#));
        assert!(!block.matches_request(Some("detail=false&detail=true"), b""));
        assert!(!block.matches_request(Some("detail=false"), br#"{"detail": true}"#));
        assert!(!block.matches_request(None, b"[]"));
        assert!(!pattern(json!([])).matches_request(None, b""));
    }
}
