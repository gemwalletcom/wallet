use std::collections::BTreeMap;
use std::error::Error;
use std::time::Duration;

use gem_auth::sign_device_request;
use gem_client::{DEFAULT_REQUEST_TIMEOUT, Response};
use primitives::unix_timestamp;
use reqwest::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use reqwest::{Method, Request, Url};
use serde::de::Error as DeserializeError;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use serde_serializers::duration;

use crate::check::{Failure, FailureReason};
use crate::client::is_websocket;
use crate::expectation::{Expectations, find};
use crate::variables::{Variables, expand, expand_text};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Step {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default, deserialize_with = "deserialize_method")]
    method: Method,
    url: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    body: Option<Value>,
    sign: Option<Sign>,
    #[serde(default = "default_timeout", deserialize_with = "duration::deserialize")]
    pub(crate) timeout: Duration,
    #[serde(default)]
    expect: Expectations,
    #[serde(default)]
    pub(crate) warning: Vec<FailureReason>,
    #[serde(default)]
    pub(crate) save: BTreeMap<String, String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Sign {
    wallet: Option<String>,
    method: Option<String>,
}

fn default_timeout() -> Duration {
    DEFAULT_REQUEST_TIMEOUT
}

fn deserialize_method<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Method, D::Error> {
    String::deserialize(deserializer)?.parse().map_err(DeserializeError::custom)
}

impl Step {
    pub(crate) fn request(&self, saved: &Variables, private_key: &[u8]) -> Result<Request, Box<dyn Error + Send + Sync>> {
        let get = |name: &str| saved.get(name).cloned();
        let url = expand_text(&self.url, &get)?.parse::<Url>()?;
        let mut request = Request::new(self.method.clone(), url);
        *request.timeout_mut() = Some(self.timeout);

        let body = match self.body.clone().map(|body| expand(body, &get)).transpose()? {
            Some(Value::String(text)) => text.into_bytes(),
            Some(body) => {
                request.headers_mut().insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
                serde_json::to_vec(&body)?
            }
            None => vec![],
        };
        for (name, value) in &self.headers {
            request.headers_mut().insert(name.parse::<HeaderName>()?, expand_text(value, &get)?.parse()?);
        }
        if let Some(sign) = &self.sign {
            let url = request.url();
            let target = url.query().map_or_else(|| url.path().to_string(), |query| format!("{}?{query}", url.path()));
            let method = sign.method.as_deref().unwrap_or(self.method.as_str());
            let signed_body = if is_websocket(url) { &[] } else { body.as_slice() };
            for (name, value) in sign_device_request(private_key, method, &target, sign.wallet.as_deref(), signed_body, unix_timestamp())? {
                request.headers_mut().insert(name.parse::<HeaderName>()?, value.parse()?);
            }
        }
        if !body.is_empty() {
            *request.body_mut() = Some(body.into());
        }
        Ok(request)
    }

    pub(crate) fn accept(&self, response: &Response, latency: Duration) -> Result<Variables, Failure> {
        let body = serde_json::from_slice(&response.data).unwrap_or_default();
        self.expect
            .check(response.status, &body, latency)
            .and_then(|()| self.save.iter().map(|(name, path)| Ok((name.clone(), find(&body, path)?.clone()))).collect())
            .map_err(|failure| failure.with_response(&response.data))
    }
}
