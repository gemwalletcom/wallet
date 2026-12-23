use std::{error::Error, fmt};

use strum::{AsRefStr, Display};

use crate::failure_reason::FailureReason;

#[derive(Debug, Clone, Copy, PartialEq, Eq, AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub(super) enum NodeMonitorError {
    Upstream(FailureReason),
    Request,
    RequestFailures,
    SlowRequests,
}

impl NodeMonitorError {
    pub(super) fn from_error(error: &(dyn Error + Send + Sync + 'static)) -> Self {
        match FailureReason::from_error(error) {
            FailureReason::RequestError => Self::Request,
            reason => Self::Upstream(reason),
        }
    }

    pub(super) fn from_request_failure(reason: FailureReason) -> Self {
        match reason {
            FailureReason::Slow => Self::SlowRequests,
            _ => Self::RequestFailures,
        }
    }
}

impl fmt::Display for NodeMonitorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Upstream(reason) => reason.fmt(formatter),
            Self::Request => FailureReason::RequestError.fmt(formatter),
            Self::RequestFailures | Self::SlowRequests => formatter.write_str(self.as_ref()),
        }
    }
}

#[derive(Debug, PartialEq, Display)]
#[strum(serialize_all = "snake_case")]
pub(super) enum NodeSwitchReason {
    BlockHeight,
    #[strum(to_string = "{error}")]
    CurrentNodeError {
        error: NodeMonitorError,
        message: String,
    },
    Latency,
    PreferredNode,
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_client::ClientError;

    #[test]
    fn switch_reason_names_current_node_errors() {
        let cases = [
            (NodeMonitorError::Upstream(FailureReason::Timeout), "timeout"),
            (NodeMonitorError::Upstream(FailureReason::Status(429)), "status=429"),
            (NodeMonitorError::Upstream(FailureReason::ConnectError), "connect_error"),
            (NodeMonitorError::Request, "request_error"),
            (NodeMonitorError::RequestFailures, "request_failures"),
            (NodeMonitorError::SlowRequests, "slow_requests"),
        ];

        for (error, expected) in cases {
            assert_eq!(NodeSwitchReason::CurrentNodeError { error, message: "error detail".to_string() }.to_string(), expected);
        }
        assert_eq!(NodeSwitchReason::PreferredNode.to_string(), "preferred_node");
        assert_eq!(NodeSwitchReason::Latency.to_string(), "latency");
    }

    #[test]
    fn current_node_error_uses_shared_failure_reason() {
        let cases: [(ClientError, NodeMonitorError); 3] = [
            (ClientError::Timeout, NodeMonitorError::Upstream(FailureReason::Timeout)),
            (ClientError::Http { status: 503, body: Vec::new() }, NodeMonitorError::Upstream(FailureReason::Status(503))),
            (ClientError::Network("request failed".to_string()), NodeMonitorError::Upstream(FailureReason::Transport)),
        ];

        for (error, expected) in cases {
            assert_eq!(NodeMonitorError::from_error(&error), expected);
        }
    }
}
