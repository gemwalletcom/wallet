use std::collections::HashMap;

use config::ConfigError;
use serde_json::Value;
use settings::expand_variables;

pub(crate) type Variables = HashMap<String, Value>;

pub(crate) fn expand_text(text: &str, get: &dyn Fn(&str) -> Option<Value>) -> Result<String, ConfigError> {
    expand_variables(text, |name| {
        get(name).map(|value| match value {
            Value::String(text) => text,
            value => value.to_string(),
        })
    })
}

pub(crate) fn expand(value: Value, get: &dyn Fn(&str) -> Option<Value>) -> Result<Value, ConfigError> {
    match value {
        Value::String(text) => match text.strip_prefix("${").and_then(|text| text.strip_suffix('}')).and_then(get) {
            Some(value) => Ok(value),
            None => expand_text(&text, get).map(Value::String),
        },
        Value::Array(items) => items.into_iter().map(|item| expand(item, get)).collect(),
        Value::Object(fields) => fields.into_iter().map(|(name, value)| Ok((name, expand(value, get)?))).collect(),
        value => Ok(value),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn test_expand() {
        let get = |name: &str| match name {
            "quote" => Some(json!({ "amount": "5" })),
            "count" => Some(json!(2)),
            _ => None,
        };

        assert_eq!(expand(json!({ "quote": "${quote}", "ids": ["id-${count}"] }), &get).unwrap(), json!({ "quote": { "amount": "5" }, "ids": ["id-2"] }));
        assert_eq!(expand(json!("${missing}"), &get).unwrap_err().to_string(), "missing variable: missing");
    }
}
