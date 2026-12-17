use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::Notify;
use tokio::time::Instant;

use super::failure_tracker::FailureTracker;
use crate::config::{FailureTriggerConfig, Url};
use crate::failure_reason::FailureReason;

struct RequestFailureState {
    active_url: Url,
    tracker: FailureTracker,
    pending: Option<FailureReason>,
}

struct RequestFailureSignalInner {
    config: FailureTriggerConfig,
    state: Mutex<RequestFailureState>,
    notify: Notify,
}

#[derive(Clone)]
pub(super) struct RequestFailureSignal {
    inner: Arc<RequestFailureSignalInner>,
}

impl RequestFailureSignal {
    pub(super) fn new(active_url: Url, config: FailureTriggerConfig) -> Self {
        Self {
            inner: Arc::new(RequestFailureSignalInner {
                config,
                state: Mutex::new(RequestFailureState {
                    active_url,
                    tracker: FailureTracker::default(),
                    pending: None,
                }),
                notify: Notify::new(),
            }),
        }
    }

    pub(super) fn report(&self, url: &Url, failure: Option<FailureReason>) {
        {
            let mut state = self.state();
            if state.active_url != *url || !state.tracker.record(failure.is_some(), Instant::now(), &self.inner.config) {
                return;
            }
            state.pending = failure;
        }
        self.inner.notify.notify_one();
    }

    pub(super) async fn wait(&self) -> (Url, FailureReason) {
        loop {
            let notified = self.inner.notify.notified();
            if let Some(pending) = self.take_pending() {
                return pending;
            }
            notified.await;
        }
    }

    pub(super) fn check_completed(&self, url: &Url) {
        let mut state = self.state();
        if state.active_url != *url {
            state.active_url = url.clone();
            state.tracker = FailureTracker::default();
        } else {
            state.tracker.clear_samples();
        }
        state.pending = None;
    }

    fn state(&self) -> MutexGuard<'_, RequestFailureState> {
        self.inner.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn take_pending(&self) -> Option<(Url, FailureReason)> {
        let mut state = self.state();
        let reason = state.pending.take()?;
        Some((state.active_url.clone(), reason))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_tracks_only_the_active_url() {
        let first = Url::mock("https://first");
        let fallback = Url::mock("https://fallback");
        let signal = RequestFailureSignal::new(
            first.clone(),
            FailureTriggerConfig {
                failures: 2,
                rate: 100,
                ..FailureTriggerConfig::mock()
            },
        );

        signal.report(&fallback, Some(FailureReason::Timeout));
        signal.report(&fallback, Some(FailureReason::Timeout));
        assert!(signal.state().pending.is_none());

        signal.report(&first, Some(FailureReason::Timeout));
        signal.check_completed(&first);
        signal.report(&first, Some(FailureReason::Timeout));
        assert!(signal.state().pending.is_none());
        signal.report(&first, Some(FailureReason::Timeout));
        assert_eq!(signal.wait().await, (first.clone(), FailureReason::Timeout));

        signal.check_completed(&fallback);
        signal.report(&first, Some(FailureReason::Timeout));
        signal.report(&first, Some(FailureReason::Timeout));
        assert!(signal.state().pending.is_none());

        signal.report(&fallback, Some(FailureReason::Timeout));
        signal.report(&fallback, Some(FailureReason::Timeout));
        assert_eq!(signal.wait().await, (fallback, FailureReason::Timeout));
    }

    #[tokio::test]
    async fn test_trigger_carries_the_failure_that_tripped_it() {
        let url = Url::mock("https://slow");
        let signal = RequestFailureSignal::new(
            url.clone(),
            FailureTriggerConfig {
                failures: 2,
                rate: 100,
                ..FailureTriggerConfig::mock()
            },
        );

        signal.report(&url, Some(FailureReason::Timeout));
        signal.report(&url, None);
        signal.report(&url, Some(FailureReason::Timeout));
        assert!(signal.state().pending.is_none());
        signal.report(&url, Some(FailureReason::Slow));
        assert_eq!(signal.wait().await, (url, FailureReason::Slow));
    }
}
