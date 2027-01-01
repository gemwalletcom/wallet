use std::collections::{BTreeMap, HashMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use futures::StreamExt;
use futures::stream::{self, BoxStream};
use gem_client::{ClientError, Response};
use primitives::testkit::signer_mock::TEST_PRIVATE_KEY;
use reqwest::Request;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use crate::check::{Attempt, Check, CheckRun, Failure, FailureReason, Retry, StepRun, Urgency};
use crate::client::CheckClient;
use crate::keys::CheckerKeys;
use crate::loader::LogConfig;
use crate::runner::{CheckReporter, Checker};
use crate::step::Step;

type MockResponses = Vec<Result<Response, ClientError>>;

#[derive(Default)]
pub struct MockCheckClient {
    responses: Mutex<VecDeque<MockResponses>>,
    pub requests: Mutex<Vec<Request>>,
}

impl MockCheckClient {
    pub fn new(responses: impl IntoIterator<Item = MockResponses>) -> Self {
        Self {
            responses: Mutex::new(responses.into_iter().collect()),
            requests: Mutex::default(),
        }
    }
}

impl CheckClient for MockCheckClient {
    fn send(&self, request: Request) -> BoxStream<'_, Result<Response, ClientError>> {
        self.requests.lock().unwrap_or_else(PoisonError::into_inner).push(request);
        let responses = self.responses.lock().unwrap_or_else(PoisonError::into_inner).pop_front().unwrap_or_default();
        stream::iter(responses).chain(stream::pending()).boxed()
    }
}

pub struct MockCheckReporter;

impl CheckReporter for MockCheckReporter {
    fn report(&self, _check: &Check, _run: &CheckRun) {}
}

pub fn mock_response(status: impl Into<Option<u16>>, body: &Value) -> Response {
    Response {
        status: status.into(),
        headers: HashMap::new(),
        data: body.to_string().into_bytes(),
    }
}

impl CheckerKeys {
    pub fn mock() -> Self {
        Self {
            device: vec![1; 32],
            wallet: TEST_PRIVATE_KEY.to_vec(),
        }
    }
}

impl Checker {
    pub fn mock(client: Arc<MockCheckClient>) -> Self {
        Self {
            client,
            reporter: Arc::new(MockCheckReporter),
            keys: CheckerKeys::mock(),
            limit: Semaphore::new(1),
            log: LogConfig { length: 100 },
        }
    }
}

impl Check {
    pub fn mock() -> Self {
        Self::mock_with_steps(&[json!({ "url": "https://example.com" })])
    }

    pub fn mock_with_steps(steps: &[Value]) -> Self {
        Self {
            group: "Example".to_string(),
            name: "Order".to_string(),
            urgency: Urgency::High,
            labels: BTreeMap::from([("chain".to_string(), "ethereum".to_string())]),
            details: "GET https://example.com".to_string(),
            interval: Duration::from_secs(60),
            recheck: Duration::from_secs(10),
            retry: Retry {
                attempts: NonZeroUsize::MIN.saturating_add(1),
                delay: Duration::from_secs(1),
            },
            steps: steps.iter().map(|step| Step::deserialize(step).unwrap()).collect(),
        }
    }
}

impl CheckRun {
    pub fn mock(failures: &[Option<FailureReason>]) -> Self {
        let attempts = failures
            .iter()
            .map(|reason| Attempt {
                steps: vec![StepRun {
                    name: "Quote".to_string(),
                    latency: Duration::from_millis(400),
                    answer: None,
                    values: reason.is_none().then(|| ("amount".to_string(), 0.5)).into_iter().collect(),
                    failure: reason.map(|reason| Failure::new(reason, "failed")),
                }],
            })
            .collect();
        Self { attempts }
    }
}
