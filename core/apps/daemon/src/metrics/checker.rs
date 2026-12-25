use checker::{Check, CheckRun, CheckState, FailureReason, StepRun, Urgency};
use metrics::{Counter, Family, Gauge, Histogram, LabelEncoder, LabelSet, MetricsRegistry};
use strum::IntoEnumIterator;

use super::MetricsProvider;

const DURATION_BUCKETS: [f64; 12] = [0.1, 0.25, 0.5, 1.0, 2.0, 3.0, 5.0, 7.0, 10.0, 15.0, 30.0, 60.0];

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct CheckLabels {
    category: String,
    group: String,
    check: String,
    urgency: Urgency,
}

impl CheckLabels {
    fn new(check: &Check) -> Self {
        Self {
            category: check.category.clone(),
            group: check.group.clone(),
            check: check.name.clone(),
            urgency: check.urgency,
        }
    }
}

impl LabelSet for CheckLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        encoder.add("category", &self.category);
        encoder.add("group", &self.group);
        encoder.add("check", &self.check);
        encoder.add("urgency", self.urgency.as_ref());
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct StateLabels {
    check: CheckLabels,
    state: CheckState,
}

impl LabelSet for StateLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.check.encode(encoder);
        encoder.add("state", self.state.as_ref());
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct StepLabels {
    run: StateLabels,
    step: String,
}

impl LabelSet for StepLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.run.encode(encoder);
        encoder.add("step", &self.step);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct ErrorLabels {
    step: StepLabels,
    reason: FailureReason,
}

impl LabelSet for ErrorLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.step.encode(encoder);
        encoder.add("reason", self.reason.as_ref());
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct DetailsLabels {
    check: CheckLabels,
    details: String,
}

impl LabelSet for DetailsLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.check.encode(encoder);
        encoder.add("details", &self.details);
    }
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
struct ValueLabels {
    check: CheckLabels,
    name: String,
}

impl LabelSet for ValueLabels {
    fn encode(&self, encoder: &mut LabelEncoder<'_>) {
        self.check.encode(encoder);
        encoder.add("name", &self.name);
    }
}

pub struct CheckerMetrics {
    details: Family<DetailsLabels, Gauge>,
    interval: Family<CheckLabels, Gauge<u64>>,
    values: Family<ValueLabels, Gauge<f64>>,
    state: Family<StateLabels, Gauge>,
    runs: Family<StateLabels, Counter>,
    errors: Family<ErrorLabels, Counter>,
    duration: Family<StepLabels, Histogram>,
}

impl CheckerMetrics {
    pub fn new() -> Self {
        Self {
            details: Family::default(),
            interval: Family::default(),
            values: Family::default(),
            state: Family::default(),
            runs: Family::default(),
            errors: Family::default(),
            duration: Family::new_with_constructor(|| Histogram::new(DURATION_BUCKETS)),
        }
    }

    pub fn record(&self, check: &Check, run: &CheckRun) {
        let labels = StateLabels {
            check: CheckLabels::new(check),
            state: run.state(),
        };
        for state in CheckState::iter() {
            self.state.get_or_create(&StateLabels { state, ..labels.clone() }).set(i64::from(state == labels.state));
        }
        self.details
            .get_or_create(&DetailsLabels {
                check: labels.check.clone(),
                details: check.details.clone(),
            })
            .set(1);
        self.interval.get_or_create(&labels.check).set(check.interval_after(labels.state).as_secs());
        for (name, value) in run.values() {
            self.values
                .get_or_create(&ValueLabels {
                    check: labels.check.clone(),
                    name: name.clone(),
                })
                .set(*value);
        }
        for step in run.attempts.iter().flat_map(|attempt| &attempt.steps) {
            self.record_step(&labels, step);
        }
        self.runs.get_or_create(&labels).inc();
    }

    fn record_step(&self, run: &StateLabels, step: &StepRun) {
        let labels = StepLabels { run: run.clone(), step: step.name.clone() };
        self.duration.get_or_create(&labels).observe(step.latency.as_secs_f64());
        if let Some(failure) = &step.failure {
            self.errors.get_or_create(&ErrorLabels { step: labels, reason: failure.reason }).inc();
        }
    }
}

impl MetricsProvider for CheckerMetrics {
    fn register(&self, registry: &mut MetricsRegistry) {
        registry.register("check_details", "What a check requests, expects and records", self.details.clone());
        registry.register("check_interval_seconds", "Time between runs of a check in the state its last run ended in", self.interval.clone());
        registry.register("check_value", "Value a check last recorded from a response", self.values.clone());
        registry.register("check_state", "Whether the last run of a check ended in a state", self.state.clone());
        registry.register("check_runs", "Check runs by final state", self.runs.clone());
        registry.register("check_errors", "Failed check steps by reason and the final state of their run", self.errors.clone());
        registry.register("check_duration_seconds", "Duration of a check step in seconds by the final state of its run", self.duration.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record() {
        let metrics = CheckerMetrics::new();
        metrics.record(&Check::mock(), &CheckRun::mock(&[Some(FailureReason::Timeout), None]));
        metrics.record(&Check::mock(), &CheckRun::mock(&[Some(FailureReason::Status), Some(FailureReason::Status)]));

        let mut registry = MetricsRegistry::new();
        metrics.register(&mut registry);
        let output = registry.encode();

        for line in [
            r#"check_details{category="Services",group="Example",check="Order",urgency="high",details="GET https://example.com"} 1"#,
            r#"check_interval_seconds{category="Services",group="Example",check="Order",urgency="high"} 10"#,
            r#"check_value{category="Services",group="Example",check="Order",urgency="high",name="amount"} 0.5"#,
            r#"check_state{category="Services",group="Example",check="Order",urgency="high",state="passed"} 0"#,
            r#"check_state{category="Services",group="Example",check="Order",urgency="high",state="failed"} 1"#,
            r#"check_runs_total{category="Services",group="Example",check="Order",urgency="high",state="passed"} 1"#,
            r#"check_runs_total{category="Services",group="Example",check="Order",urgency="high",state="failed"} 1"#,
            r#"check_errors_total{category="Services",group="Example",check="Order",urgency="high",state="passed",step="Quote",reason="timeout"} 1"#,
            r#"check_errors_total{category="Services",group="Example",check="Order",urgency="high",state="failed",step="Quote",reason="status"} 2"#,
            r#"check_duration_seconds_count{category="Services",group="Example",check="Order",urgency="high",state="failed",step="Quote"} 2"#,
        ] {
            assert!(output.contains(line), "{line}");
        }
    }
}
