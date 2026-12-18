use primitives::ResponseError;
use primitives::hex;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

use crate::{CONTENT_TYPE, ContentType, MULTIPART_FORM_DATA};

#[derive(Debug, Clone)]
pub struct Response {
    pub status: Option<u16>,
    pub headers: HashMap<String, String>,
    pub data: Vec<u8>,
}

#[derive(Clone, PartialEq)]
pub enum ClientError<E = Vec<u8>> {
    Network(String),
    Timeout,
    Http { status: u16, body: E },
    Response { status: u16, message: String, body: Vec<u8> },
    Serialization(String),
}

impl<E> ClientError<E> {
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Http { status, .. } | Self::Response { status, .. } => Some(*status),
            Self::Network(_) | Self::Timeout | Self::Serialization(_) => None,
        }
    }

    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Network(_) | Self::Timeout => true,
            Self::Http { status, .. } | Self::Response { status, .. } => *status == 429 || *status >= 500,
            Self::Serialization(_) => false,
        }
    }
}

impl ClientError {
    pub fn decode_body<E: DeserializeOwned>(self) -> ClientError<Option<E>> {
        match self {
            Self::Http { status, body } => ClientError::Http {
                status,
                body: serde_json::from_slice(&body).ok(),
            },
            Self::Network(message) => ClientError::Network(message),
            Self::Timeout => ClientError::Timeout,
            Self::Response { status, message, body } => ClientError::Response { status, message, body },
            Self::Serialization(message) => ClientError::Serialization(message),
        }
    }
}

impl fmt::Debug for ClientError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(msg) => f.debug_tuple("Network").field(msg).finish(),
            Self::Timeout => write!(f, "Timeout"),
            Self::Http { status, body } => {
                let body_str = String::from_utf8_lossy(&body[..body.len().min(256)]);
                f.debug_struct("Http").field("status", status).field("body", &body_str).finish()
            }
            Self::Response { status, message, .. } => f.debug_struct("Response").field("status", status).field("message", message).finish(),
            Self::Serialization(msg) => f.debug_tuple("Serialization").field(msg).finish(),
        }
    }
}

pub fn decode_json_byte_array(values: Vec<Value>) -> Result<Vec<u8>, ClientError> {
    let mut bytes = Vec::with_capacity(values.len());
    for value in values {
        let byte = value.as_u64().ok_or_else(|| ClientError::Serialization("Expected byte array for binary content-type".to_string()))?;
        if byte > u8::MAX as u64 {
            return Err(ClientError::Serialization("Binary body byte out of range".to_string()));
        }
        bytes.push(byte as u8);
    }
    Ok(bytes)
}

impl<E> fmt::Display for ClientError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(msg) => write!(f, "Network error: {}", msg),
            Self::Timeout => write!(f, "Timeout error"),
            Self::Http { status, .. } => write!(f, "HTTP error: status {}", status),
            Self::Response { message, .. } => write!(f, "{}", message),
            Self::Serialization(msg) => write!(f, "{}", msg),
        }
    }
}

impl std::error::Error for ClientError {}

impl From<serde_json::Error> for ClientError {
    fn from(err: serde_json::Error) -> Self {
        ClientError::Serialization(format!("JSON error: {err}"))
    }
}

pub fn encode_request_body<T: Serialize>(headers: &HashMap<String, String>, body: &T) -> Result<Vec<u8>, ClientError> {
    let content_type = headers.get(CONTENT_TYPE).map(String::as_str);
    let is_multipart = content_type.is_some_and(|value| value.starts_with(MULTIPART_FORM_DATA));
    match content_type.and_then(|value| ContentType::from_str(value).ok()) {
        Some(ContentType::TextPlain) | Some(ContentType::ApplicationFormUrlEncoded) => match serde_json::to_value(body)? {
            Value::String(text) => Ok(text.into_bytes()),
            _ => Err(ClientError::Serialization("Expected string body for text content-type".to_string())),
        },
        Some(ContentType::ApplicationXBinary) | Some(ContentType::ApplicationAptosBcs) => decode_binary_body(serde_json::to_value(body)?),
        _ if is_multipart => decode_binary_body(serde_json::to_value(body)?),
        _ => Ok(serde_json::to_vec(body)?),
    }
}

fn decode_binary_body(value: Value) -> Result<Vec<u8>, ClientError> {
    match value {
        Value::String(text) => hex::decode(&text).map_err(|error| ClientError::Serialization(format!("Failed to decode hex string: {error}"))),
        Value::Array(values) => decode_json_byte_array(values),
        _ => Err(ClientError::Serialization("Expected hex string or byte array body for binary content-type".to_string())),
    }
}

pub fn deserialize_response<R>(response: &Response) -> Result<R, ClientError>
where
    R: DeserializeOwned,
{
    if http_error_status(response).is_some() {
        validate_response(response)?;
    }
    match serde_json::from_slice(&response.data) {
        Ok(value) => Ok(value),
        Err(error) => {
            validate_response(response)?;
            Err(ClientError::Serialization(error.to_string()))
        }
    }
}

pub fn validate_response(response: &Response) -> Result<(), ClientError> {
    if let Ok(body) = serde_json::from_slice::<ResponseError>(&response.data) {
        return Err(ClientError::Response {
            status: response.status.unwrap_or_default(),
            message: body.error.message,
            body: response.data.clone(),
        });
    }
    match http_error_status(response) {
        Some(status) => Err(ClientError::Http { status, body: response.data.clone() }),
        None => Ok(()),
    }
}

fn http_error_status(response: &Response) -> Option<u16> {
    response.status.filter(|status| !(200..400).contains(status))
}

#[cfg(test)]
mod tests {
    use super::*;

    const USERNAME_ERROR: &str = include_str!("../testdata/response_error_message.json");
    const USERNAME_ERROR_MESSAGE: &str = "Username must contain only letters and digits";

    #[test]
    fn test_is_retryable() {
        let http = |status| -> ClientError { ClientError::Http { status, body: vec![] } };
        assert!(http(429).is_retryable());
        assert!(http(503).is_retryable());
        assert!(ClientError::<Vec<u8>>::Timeout.is_retryable());
        assert!(ClientError::<Vec<u8>>::Network("reset".into()).is_retryable());
        assert!(!http(404).is_retryable());
        assert!(!ClientError::<Vec<u8>>::Serialization("invalid".into()).is_retryable());
    }

    #[test]
    fn test_validate_response() {
        assert_eq!(
            validate_response(&Response {
                status: Some(200),
                headers: HashMap::new(),
                data: USERNAME_ERROR.as_bytes().to_vec()
            }),
            Err(ClientError::Response {
                status: 200,
                message: USERNAME_ERROR_MESSAGE.to_string(),
                body: USERNAME_ERROR.as_bytes().to_vec(),
            })
        );
        assert_eq!(
            validate_response(&Response {
                status: Some(400),
                headers: HashMap::new(),
                data: USERNAME_ERROR.as_bytes().to_vec()
            }),
            Err(ClientError::Response {
                status: 400,
                message: USERNAME_ERROR_MESSAGE.to_string(),
                body: USERNAME_ERROR.as_bytes().to_vec(),
            })
        );
        assert_eq!(
            validate_response(&Response {
                status: Some(502),
                headers: HashMap::new(),
                data: b"Bad Gateway".to_vec()
            }),
            Err(ClientError::Http { status: 502, body: b"Bad Gateway".to_vec() })
        );
        assert_eq!(
            validate_response(&Response {
                status: Some(200),
                headers: HashMap::new(),
                data: br#"{"points":1}"#.to_vec()
            }),
            Ok(())
        );
    }

    #[test]
    fn test_deserialize_response() {
        assert_eq!(
            deserialize_response::<bool>(&Response {
                status: Some(200),
                headers: HashMap::new(),
                data: b"true".to_vec()
            }),
            Ok(true)
        );
        assert_eq!(
            deserialize_response::<bool>(&Response {
                status: Some(200),
                headers: HashMap::new(),
                data: USERNAME_ERROR.as_bytes().to_vec()
            }),
            Err(ClientError::Response {
                status: 200,
                message: USERNAME_ERROR_MESSAGE.to_string(),
                body: USERNAME_ERROR.as_bytes().to_vec(),
            })
        );
    }

    #[test]
    fn test_deserialize_response_rejects_http_errors() {
        for status in [400, 401, 403, 404, 429, 500, 502, 503] {
            for data in [b"true".to_vec(), b"{}".to_vec(), b"null".to_vec(), Vec::new()] {
                let response = Response {
                    status: Some(status),
                    headers: HashMap::new(),
                    data: data.clone(),
                };
                assert_eq!(deserialize_response::<Value>(&response), Err(ClientError::Http { status, body: data }));
            }
        }
    }

    #[test]
    fn test_deserialize_response_preserves_http_error_body() {
        let response = Response {
            status: Some(404),
            headers: HashMap::new(),
            data: br#"{"reason":"Not found"}"#.to_vec(),
        };
        let error = deserialize_response::<Value>(&response).unwrap_err();

        match error.decode_body::<HashMap<String, String>>() {
            ClientError::Http { status, body } => assert_eq!((status, body), (404, Some(HashMap::from([("reason".to_string(), "Not found".to_string())])))),
            error => panic!("Unexpected error: {error}"),
        }
    }

    #[test]
    fn test_deserialize_response_preserves_api_error() {
        for status in [400, 404, 500] {
            assert_eq!(
                deserialize_response::<Value>(&Response {
                    status: Some(status),
                    headers: HashMap::new(),
                    data: USERNAME_ERROR.as_bytes().to_vec()
                }),
                Err(ClientError::Response {
                    status,
                    message: USERNAME_ERROR_MESSAGE.to_string(),
                    body: USERNAME_ERROR.as_bytes().to_vec(),
                })
            );
        }
    }

    #[test]
    fn test_deserialize_response_preserves_success_and_redirect_policy() {
        for status in [None, Some(200), Some(201), Some(299), Some(302), Some(399)] {
            assert_eq!(
                deserialize_response::<bool>(&Response {
                    status,
                    headers: HashMap::new(),
                    data: b"true".to_vec()
                }),
                Ok(true)
            );
        }
    }

    #[test]
    fn test_deserialize_response_rejects_empty_json_body() {
        assert!(matches!(
            deserialize_response::<Option<Value>>(&Response {
                status: Some(204),
                headers: HashMap::new(),
                data: Vec::new()
            }),
            Err(ClientError::Serialization(_))
        ));
    }
}
