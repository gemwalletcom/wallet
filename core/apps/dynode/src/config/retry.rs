use std::slice;
use std::time::Duration;

use serde::Deserialize;
use serde_json::Value;
use serde_serializers::duration;

#[derive(Debug, Deserialize, Clone, Default)]
pub struct ErrorMatcherConfig {
    pub status: Option<u16>,
    pub message: Option<String>,
    pub cause: Option<String>,
}

#[derive(Debug, Default)]
pub struct ErrorBody<'a> {
    pub message: Option<&'a str>,
    pub cause: Option<&'a str>,
}

impl<'a> From<&'a Value> for ErrorBody<'a> {
    fn from(body: &'a Value) -> Self {
        let body = body.get("result").filter(|result| result.get("status").and_then(Value::as_str) == Some("error")).unwrap_or(body);
        let error = body.get("error");
        Self {
            message: error
                .and_then(|error| error.as_str().or_else(|| error.get("message").and_then(Value::as_str)))
                .or_else(|| body.get("message").and_then(Value::as_str)),
            cause: error.and_then(|error| error.pointer("/cause/name")).and_then(Value::as_str),
        }
    }
}

impl<'a> ErrorBody<'a> {
    pub fn calls(body: &'a Value) -> impl Iterator<Item = Self> {
        match body {
            Value::Array(calls) => calls.as_slice(),
            body => slice::from_ref(body),
        }
        .iter()
        .map(Self::from)
    }
}

impl ErrorMatcherConfig {
    pub fn matches(&self, status: u16, error: &ErrorBody) -> bool {
        if self.status.is_some_and(|expected| expected != status) || self.cause.as_deref().is_some_and(|cause| error.cause != Some(cause)) {
            return false;
        }

        match self.message.as_deref() {
            Some(pattern) => {
                let pattern = pattern.trim();
                !pattern.is_empty() && error.message.is_some_and(|message| message.to_ascii_lowercase().contains(&pattern.to_ascii_lowercase()))
            }
            None => self.status.is_some() || self.cause.is_some(),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
#[serde(default)]
pub struct RetryConfig {
    pub enabled: bool,
    pub attempts: usize,
    pub errors: Vec<ErrorMatcherConfig>,
    pub ignore: Vec<ErrorMatcherConfig>,
    #[serde(deserialize_with = "duration::deserialize")]
    pub cooldown: Duration,
    pub statuses: Vec<u16>,
}

impl Default for RetryConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            attempts: 0,
            errors: Vec::new(),
            ignore: Vec::new(),
            cooldown: Duration::from_secs(60),
            statuses: vec![403, 429],
        }
    }
}

impl RetryConfig {
    pub fn effective_attempts(&self, urls_count: usize) -> usize {
        if self.attempts == 0 { urls_count } else { self.attempts.min(urls_count) }
    }

    pub fn retries(&self, status: u16, body: &[u8]) -> bool {
        let body = serde_json::from_slice::<Value>(body).unwrap_or_default();
        let text = ErrorBody {
            message: body.as_str(),
            ..ErrorBody::default()
        };
        self.matches_error(status, &text) || ErrorBody::calls(&body).any(|error| !self.ignores(status, &error) && self.matches_error(status, &error))
    }

    pub fn ignores(&self, status: u16, error: &ErrorBody) -> bool {
        self.ignore.iter().any(|rule| rule.matches(status, error))
    }

    fn matches_error(&self, status: u16, error: &ErrorBody) -> bool {
        self.errors.iter().any(|rule| rule.matches(status, error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn message(text: &str) -> ErrorBody<'_> {
        ErrorBody { message: Some(text), cause: None }
    }

    #[test]
    fn test_matches_message() {
        let rule = ErrorMatcherConfig {
            message: Some(" Rate Limit ".to_string()),
            ..ErrorMatcherConfig::default()
        };

        assert!(rule.matches(200, &message("rate limit exceeded")));
        assert!(rule.matches(400, &message("Rate Limit Exceeded")));
        assert!(!rule.matches(400, &message("internal server error")));
        assert!(!rule.matches(400, &message("")));
        assert!(!rule.matches(400, &ErrorBody::default()));
    }

    #[test]
    fn test_matches_empty_rule() {
        let rule = ErrorMatcherConfig::default();
        assert!(!rule.matches(400, &message("error")));

        let rule = ErrorMatcherConfig {
            status: Some(400),
            message: Some(" ".to_string()),
            ..ErrorMatcherConfig::default()
        };
        assert!(!rule.matches(400, &message("error")));
    }

    #[test]
    fn test_matches_status() {
        let rule = ErrorMatcherConfig {
            status: Some(429),
            ..ErrorMatcherConfig::default()
        };
        assert!(rule.matches(429, &ErrorBody::default()));
        assert!(rule.matches(429, &message("any error")));
        assert!(!rule.matches(500, &ErrorBody::default()));
    }

    #[test]
    fn test_matches_status_and_message() {
        let rule = ErrorMatcherConfig {
            status: Some(400),
            message: Some("502 Bad Gateway".to_string()),
            ..ErrorMatcherConfig::default()
        };
        assert!(rule.matches(400, &message("502 Bad Gateway invalid character '<'")));
        assert!(!rule.matches(200, &message("502 Bad Gateway invalid character '<'")));
        assert!(!rule.matches(400, &message("invalid transaction")));
        assert!(!rule.matches(400, &ErrorBody::default()));
    }

    #[test]
    fn test_matches_cause() {
        let rule = ErrorMatcherConfig {
            cause: Some("UNKNOWN_ACCOUNT".to_string()),
            ..ErrorMatcherConfig::default()
        };
        let body = json!({"error": {"name": "HANDLER_ERROR", "cause": {"name": "UNKNOWN_ACCOUNT"}, "code": -32000, "message": "Server error"}});
        let error = ErrorBody::from(&body);

        assert_eq!(error.message, Some("Server error"));
        assert!(rule.matches(200, &error));
        assert!(!rule.matches(200, &message("Server error")));
    }

    #[test]
    fn test_reads_an_error_result() {
        let rule = ErrorMatcherConfig {
            message: Some("tooBusy".to_string()),
            ..ErrorMatcherConfig::default()
        };
        let busy = json!({"result": {"error": "tooBusy", "error_code": 9, "error_message": "The server is too busy to help you now.", "status": "error"}});
        let answer = json!({"result": {"error": "tooBusy", "status": "success"}});

        assert!(rule.matches(200, &ErrorBody::from(&busy)));
        assert!(!rule.matches(200, &ErrorBody::from(&answer)));
    }

    #[test]
    fn test_effective_attempts() {
        let config_zero = RetryConfig::mock();
        assert_eq!(config_zero.effective_attempts(5), 5);
        assert_eq!(config_zero.effective_attempts(10), 10);

        let config_limited = RetryConfig { attempts: 3, ..RetryConfig::mock() };
        assert_eq!(config_limited.effective_attempts(5), 3);
        assert_eq!(config_limited.effective_attempts(2), 2);
    }

    #[test]
    fn test_retries_status_codes() {
        let config = RetryConfig::mock_with_errors(vec![ErrorMatcherConfig {
            status: Some(429),
            ..ErrorMatcherConfig::default()
        }]);

        assert!(config.retries(429, b""));
    }

    #[test]
    fn test_retries_jsonrpc_messages() {
        let config = RetryConfig::mock_with_errors(vec![ErrorMatcherConfig {
            message: Some("Exceeded the quota usage".to_string()),
            ..ErrorMatcherConfig::default()
        }]);

        assert!(config.retries(200, br#"{"jsonrpc":"2.0","error":{"code":-32000,"message":"Exceeded the quota usage"},"id":1}"#));
    }

    #[test]
    fn test_retries_jsonrpc_messages_in_batch() {
        let config = RetryConfig {
            ignore: vec![ErrorMatcherConfig {
                message: Some("execution reverted".to_string()),
                ..ErrorMatcherConfig::default()
            }],
            ..RetryConfig::mock_with_errors(vec![ErrorMatcherConfig {
                message: Some("overloaded".to_string()),
                ..ErrorMatcherConfig::default()
            }])
        };

        for (body, retry) in [
            (
                br#"[{"jsonrpc":"2.0","result":[],"id":1},{"jsonrpc":"2.0","error":{"code":-32603,"message":"account index service overloaded"},"id":2}]"#.as_slice(),
                true,
            ),
            (br#"[{"jsonrpc":"2.0","result":[],"id":1},{"jsonrpc":"2.0","result":[],"id":2}]"#.as_slice(), false),
            (br#"[{"jsonrpc":"2.0","error":{"code":3,"message":"execution reverted: overloaded"},"id":1}]"#.as_slice(), false),
        ] {
            assert_eq!(config.retries(200, body), retry, "{}", String::from_utf8_lossy(body));
        }
    }

    #[test]
    fn test_retries_error_message_from_rest_style_error_fields() {
        let config = RetryConfig::mock_with_errors(vec![ErrorMatcherConfig {
            message: Some("stale state".to_string()),
            ..ErrorMatcherConfig::default()
        }]);

        for (status, body, retry) in [
            (400, br#"{"code":3, "message":"refusing quote on node with stale state: invalid request", "details":[]}"#.as_slice(), true),
            (400, br#"{"error":{"code":3,"message":"refusing quote on node with stale state"}}"#.as_slice(), true),
            (400, br#"{"error":"refusing quote on node with stale state"}"#.as_slice(), true),
            (400, br#"{"code":3,"message":"trading is halted, can't process swap: invalid request","details":[]}"#.as_slice(), false),
        ] {
            assert_eq!(config.retries(status, body), retry, "{}", String::from_utf8_lossy(body));
        }
    }

    #[test]
    fn test_retries_plain_text_errors() {
        let config = RetryConfig::mock_with_errors(vec![ErrorMatcherConfig {
            message: Some("Backend error".to_string()),
            ..ErrorMatcherConfig::default()
        }]);

        for (body, retry) in [
            (br#""Backend error, StatusCode: 500, retried 0""#.as_slice(), true),
            (br#""0x397dbb446510f4df0d1b5e415b7ce""#.as_slice(), false),
            (br#"{"number":"24827084","logs":["Backend error"]}"#.as_slice(), false),
        ] {
            assert_eq!(config.retries(200, body), retry, "{}", String::from_utf8_lossy(body));
        }
    }

    #[test]
    fn test_retries_error_message_across_statuses() {
        let config = RetryConfig::mock_with_errors(vec![ErrorMatcherConfig {
            message: Some("502 Bad Gateway".to_string()),
            ..ErrorMatcherConfig::default()
        }]);
        let gateway_error = br#"{"error":"502 Bad Gateway invalid character '<' looking for beginning of value"}"#;

        for (status, body, retry) in [
            (200, gateway_error.as_slice(), true),
            (400, gateway_error.as_slice(), true),
            (500, gateway_error.as_slice(), true),
            (400, br#"{"error":"-26: txn-mempool-conflict"}"#.as_slice(), false),
            (400, br#"{"error":"transaction already in block chain"}"#.as_slice(), false),
            (400, br#"{"error":"-26: min relay fee not met"}"#.as_slice(), false),
            (400, br#"{"error":"invalid transaction"}"#.as_slice(), false),
        ] {
            assert_eq!(config.retries(status, body), retry);
        }
    }

    #[test]
    fn test_retries_ignore_rules() {
        let config = RetryConfig {
            ignore: vec![ErrorMatcherConfig {
                message: Some("execution reverted".to_string()),
                ..ErrorMatcherConfig::default()
            }],
            ..RetryConfig::mock_with_errors(vec![
                ErrorMatcherConfig {
                    status: Some(429),
                    ..ErrorMatcherConfig::default()
                },
                ErrorMatcherConfig {
                    message: Some("rate limit".to_string()),
                    ..ErrorMatcherConfig::default()
                },
                ErrorMatcherConfig {
                    message: Some("Unauthorized".to_string()),
                    ..ErrorMatcherConfig::default()
                },
            ])
        };

        for (status, body, retry) in [
            (200, br#"{"error":{"code":3,"message":"execution reverted: Unauthorized","data":"0x"}}"#.as_slice(), false),
            (200, br#"{"error":{"code":-32000,"message":"Execution reverted: rate limit"}}"#.as_slice(), false),
            (429, br#"{"error":{"code":3,"message":"execution reverted"}}"#.as_slice(), true),
            (200, br#"{"error":{"code":-32000,"message":"rate limit exceeded"}}"#.as_slice(), true),
            (200, br#"{"error":{"code":-32001,"message":"Unauthorized"}}"#.as_slice(), true),
            (200, br#"{"error":"Unauthorized"}"#.as_slice(), true),
        ] {
            assert_eq!(config.retries(status, body), retry, "{}", String::from_utf8_lossy(body));
        }
    }

    #[test]
    fn test_retries_combined_rules() {
        let config = RetryConfig::mock_with_errors(vec![
            ErrorMatcherConfig {
                status: Some(429),
                ..ErrorMatcherConfig::default()
            },
            ErrorMatcherConfig {
                status: Some(400),
                message: Some("502 Bad Gateway".to_string()),
                ..ErrorMatcherConfig::default()
            },
        ]);

        for (status, body, retry) in [
            (429, b"rate limited".as_slice(), true),
            (400, br#"{"error":"502 Bad Gateway"}"#.as_slice(), true),
            (400, br#"{"error":{"message":"502 Bad Gateway"}}"#.as_slice(), true),
            (500, br#"{"error":"502 Bad Gateway"}"#.as_slice(), false),
            (400, br#"{"error":"invalid transaction"}"#.as_slice(), false),
            (400, br#"{"result":"502 Bad Gateway"}"#.as_slice(), false),
            (400, b"invalid json".as_slice(), false),
        ] {
            assert_eq!(config.retries(status, body), retry);
        }
    }
}
