use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Duration;

use gem_auth::sign_device_request;
use gem_client::{DEFAULT_REQUEST_TIMEOUT, Response};
use gem_derivation::derive_account_from_private_key;
use gem_wallet_auth::sign_auth_message;
use primitives::{AuthMessage, Chain, unix_timestamp};
use reqwest::header::{CONTENT_TYPE, HeaderName, HeaderValue};
use reqwest::{Method, Request, Url};
use serde::de::Error as DeserializeError;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use serde_serializers::duration;

use crate::check::Failure;
use crate::client::is_websocket;
use crate::expectation::{Expectations, find};
use crate::keys::CheckerKeys;
use crate::record::{Record, Values};
use crate::variables::{Variables, expand, expand_text};

pub(crate) const SIGNATURE: &str = "signature";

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
    accept: BTreeMap<String, Expectations>,
    #[serde(default)]
    pub(crate) save: BTreeMap<String, String>,
    #[serde(default)]
    pub(crate) record: BTreeMap<String, Record>,
}

#[derive(Debug, Default)]
pub(crate) struct Accepted {
    pub(crate) answer: Option<String>,
    pub(crate) saved: Variables,
    pub(crate) values: Values,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Sign {
    wallet: Option<String>,
    method: Option<String>,
    auth: Option<Auth>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Auth {
    chain: Chain,
    nonce: String,
}

impl Auth {
    fn sign(&self, saved: &Variables, private_key: &[u8]) -> Result<String, Box<dyn Error + Send + Sync>> {
        let message = AuthMessage {
            chain: self.chain,
            address: derive_account_from_private_key(private_key, self.chain)?.address,
            auth_nonce: expand_text(&self.nonce, &|name| saved.get(name).cloned())?,
        };
        Ok(sign_auth_message(&message, private_key)?)
    }
}

fn default_timeout() -> Duration {
    DEFAULT_REQUEST_TIMEOUT
}

fn deserialize_method<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Method, D::Error> {
    String::deserialize(deserializer)?.parse().map_err(DeserializeError::custom)
}

impl Display for Step {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if !self.name.is_empty() {
            write!(f, "{}: ", self.name)?;
        }
        write!(f, "{} {}", self.method, self.url)?;
        if let Some(body) = &self.body {
            write!(f, "\n{body:#}")?;
        }
        write!(f, "\nExpects {}", self.expect)?;
        for (answer, expect) in &self.accept {
            write!(f, "\nAccepts {answer} with {expect}")?;
        }
        for (name, record) in &self.record {
            write!(f, "\nRecords {name} from {record}")?;
        }
        Ok(())
    }
}

impl Step {
    pub(crate) fn request(&self, saved: &Variables, keys: &CheckerKeys) -> Result<Request, Box<dyn Error + Send + Sync>> {
        let auth = self.sign.as_ref().and_then(|sign| sign.auth.as_ref());
        let signature = auth.map(|auth| auth.sign(saved, &keys.wallet)).transpose()?.map(Value::String);
        let get = |name: &str| if name == SIGNATURE { signature.clone() } else { saved.get(name).cloned() };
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
            for (name, value) in sign_device_request(&keys.device, method, &target, sign.wallet.as_deref(), signed_body, unix_timestamp())? {
                request.headers_mut().insert(name.parse::<HeaderName>()?, value.parse()?);
            }
        }
        if !body.is_empty() {
            *request.body_mut() = Some(body.into());
        }
        Ok(request)
    }

    pub(crate) fn accept(&self, response: &Response, latency: Duration) -> Result<Accepted, Failure> {
        let body = serde_json::from_slice(&response.data).unwrap_or_default();
        self.read(response.status, &body, latency).map_err(|failure| failure.with_response(&response.data))
    }

    fn read(&self, status: Option<u16>, body: &Value, latency: Duration) -> Result<Accepted, Failure> {
        let mut accepted = Accepted::default();
        if let Some((answer, _)) = self.accept.iter().find(|(_, expect)| expect.check(status, body, latency).is_ok()) {
            accepted.answer = Some(answer.clone());
            return Ok(accepted);
        }
        self.expect.check(status, body, latency)?;
        for (name, path) in &self.save {
            accepted.saved.insert(name.clone(), find(body, path)?.clone());
        }
        for (name, record) in &self.record {
            accepted.values.insert(name.clone(), record.read(body)?);
        }
        Ok(accepted)
    }
}
