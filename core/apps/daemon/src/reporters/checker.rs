use std::sync::Arc;

use checker::{Check, CheckReporter, CheckRun};
use gem_tracing::{DurationMs, info_with_fields, warn_with_fields};
use number_formatter::{ValueFormatter, ValueStyle};

use crate::metrics::checker::CheckerMetrics;

pub struct CheckerReporter {
    metrics: Arc<CheckerMetrics>,
}

impl CheckerReporter {
    pub fn new(metrics: Arc<CheckerMetrics>) -> Self {
        Self { metrics }
    }
}

impl CheckReporter for CheckerReporter {
    fn report(&self, check: &Check, run: &CheckRun) {
        self.metrics.record(check, run);
        let state = run.state();
        for (step, failure) in run.attempts.iter().filter_map(|attempt| attempt.failure()) {
            warn_with_fields!(
                "check attempt failed",
                group = check.group,
                check = check.name,
                urgency = check.urgency.as_ref(),
                step = step.name,
                state = state.as_ref(),
                reason = failure.reason.as_ref(),
                duration = DurationMs(step.latency),
                error = failure.message,
                response = failure.response,
            );
        }
        let (error, response) = run.failure().map(|(_, failure)| (failure.message.as_str(), failure.response.as_str())).unwrap_or_default();
        info_with_fields!(
            "check completed",
            group = check.group,
            check = check.name,
            urgency = check.urgency.as_ref(),
            state = state.as_ref(),
            attempts = run.attempts.len(),
            values = run
                .answer()
                .map(str::to_string)
                .into_iter()
                .chain(run.values().map(|(name, value)| format!("{name} {}", ValueFormatter::format_f64(ValueStyle::Full, *value))))
                .collect::<Vec<_>>()
                .join(", "),
            duration = DurationMs(run.latency()),
            error = error,
            response = response,
        );
    }
}
