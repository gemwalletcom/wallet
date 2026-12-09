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
        let error = body.get("error");
        Self {
            message: error
                .and_then(|error| error.as_str().or_else(|| error.get("message").and_then(Value::as_str)))
                .or_else(|| body.get("message").and_then(Value::as_str)),
            cause: error.and_then(|error| error.pointer("/cause/name")).and_then(Value::as_str),
        }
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
    fn test_effective_attempts() {
        let config_zero = RetryConfig::mock();
        assert_eq!(config_zero.effective_attempts(5), 5);
        assert_eq!(config_zero.effective_attempts(10), 10);

        let config_limited = RetryConfig { attempts: 3, ..RetryConfig::mock() };
        assert_eq!(config_limited.effective_attempts(5), 3);
        assert_eq!(config_limited.effective_attempts(2), 2);
    }
}
