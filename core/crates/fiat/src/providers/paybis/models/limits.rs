use serde::Deserialize;
use std::fmt;

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum PaybisResponse<T> {
    Success(T),
    Error(PaybisError),
}

impl<T> From<PaybisResponse<T>> for Result<T, Box<dyn std::error::Error + Send + Sync>> {
    fn from(response: PaybisResponse<T>) -> Self {
        match response {
            PaybisResponse::Success(data) => Ok(data),
            PaybisResponse::Error(error) => Err(error.to_string().into()),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PaybisError {
    pub message: String,
    pub code: String,
    #[serde(default)]
    pub errors: Vec<PaybisFieldError>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PaybisFieldError {
    pub message: String,
    pub property_path: Option<String>,
}

impl fmt::Display for PaybisError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.errors.first() {
            Some(error) => write!(f, "{} ({})", error.message, error.property_path.as_deref().unwrap_or(&self.code)),
            None => write!(f, "{} ({})", self.message, self.code),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paybis_error_display() {
        let display = |json: &str| serde_json::from_str::<PaybisError>(json).unwrap().to_string();

        assert_eq!(
            display(r#"{"message":"Request validation failed","code":"VALIDATION_ERROR","errors":[{"code":"1","message":"This value should not be blank.","property_path":"partnerUserId"}]}"#),
            "This value should not be blank. (partnerUserId)"
        );
        assert_eq!(display(r#"{"message":"Quote for request not found","code":"NOT_FOUND"}"#), "Quote for request not found (NOT_FOUND)");
    }
}
