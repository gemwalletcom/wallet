use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::time::Duration;

use gem_client::ClientError;
use serde::Deserialize;
use serde_serializers::duration;
use strum::{AsRefStr, EnumIter};

use crate::record::Values;
use crate::step::Step;

#[derive(Debug)]
pub struct Check {
    pub group: String,
    pub name: String,
    pub urgency: Urgency,
    pub labels: BTreeMap<String, String>,
    pub details: String,
    pub(crate) interval: Duration,
    pub(crate) recheck: Duration,
    pub(crate) retry: Retry,
    pub(crate) steps: Vec<Step>,
}

impl Check {
    pub(crate) fn id(&self) -> String {
        format!("{} / {}", self.group, self.name)
    }

    pub(crate) fn interval_after(&self, state: CheckState) -> Duration {
        match state {
            CheckState::Passed | CheckState::Warning => self.interval,
            CheckState::Failed => self.recheck,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Retry {
    pub(crate) attempts: NonZeroUsize,
    #[serde(deserialize_with = "duration::deserialize")]
    pub(crate) delay: Duration,
}

#[derive(AsRefStr, Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum Urgency {
    Critical,
    High,
    Low,
}

#[derive(AsRefStr, Clone, Copy, Debug, EnumIter, Eq, Hash, PartialEq)]
#[strum(serialize_all = "snake_case")]
pub enum CheckState {
    Passed,
    Warning,
    Failed,
}

#[derive(Debug)]
pub struct CheckRun {
    pub attempts: Vec<Attempt>,
}

impl CheckRun {
    pub fn state(&self) -> CheckState {
        match self.failure() {
            Some((_, failure)) if failure.is_warning => CheckState::Warning,
            Some(_) => CheckState::Failed,
            None => CheckState::Passed,
        }
    }

    pub fn failure(&self) -> Option<(&StepRun, &Failure)> {
        self.attempts.last().and_then(Attempt::failure)
    }

    pub fn latency(&self) -> Duration {
        self.attempts.last().map(|attempt| attempt.steps.iter().map(|step| step.latency).sum()).unwrap_or_default()
    }

    pub fn values(&self) -> impl Iterator<Item = (&String, &f64)> {
        self.attempts.last().into_iter().flat_map(|attempt| &attempt.steps).flat_map(|step| &step.values)
    }
}

#[derive(Debug)]
pub struct Attempt {
    pub steps: Vec<StepRun>,
}

impl Attempt {
    pub fn failure(&self) -> Option<(&StepRun, &Failure)> {
        self.steps.iter().find_map(|step| step.failure.as_ref().map(|failure| (step, failure)))
    }
}

#[derive(Debug)]
pub struct StepRun {
    pub name: String,
    pub latency: Duration,
    pub values: Values,
    pub failure: Option<Failure>,
}

#[derive(AsRefStr, Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum FailureReason {
    Request,
    Connection,
    Timeout,
    Status,
    Body,
    Latency,
    Stale,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub reason: FailureReason,
    pub message: String,
    pub response: String,
    pub(crate) is_warning: bool,
}

impl Failure {
    pub(crate) fn new(reason: FailureReason, message: impl Into<String>) -> Self {
        Self {
            reason,
            message: message.into(),
            response: String::new(),
            is_warning: false,
        }
    }

    pub(crate) fn with_response(self, response: &[u8]) -> Self {
        Self {
            response: String::from_utf8_lossy(response).into_owned(),
            ..self
        }
    }
}

impl From<ClientError> for Failure {
    fn from(error: ClientError) -> Self {
        let message = error.to_string();
        match error {
            ClientError::Timeout => Self::new(FailureReason::Timeout, message),
            ClientError::Network(_) => Self::new(FailureReason::Connection, message),
            ClientError::Http { body, .. } | ClientError::Response { body, .. } => Self::new(FailureReason::Status, message).with_response(&body),
            ClientError::Serialization(_) => Self::new(FailureReason::Body, message),
        }
    }
}
