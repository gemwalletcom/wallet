use std::sync::Arc;

use async_trait::async_trait;
use streamer::{ConsumerStatus, ConsumerStatusReporter};

use crate::metrics::consumer::ConsumerMetrics;

pub struct ConsumerReporter {
    metrics: Arc<ConsumerMetrics>,
}

impl ConsumerReporter {
    pub fn new(metrics: Arc<ConsumerMetrics>) -> Self {
        Self { metrics }
    }
}

#[async_trait]
impl ConsumerStatusReporter for ConsumerReporter {
    async fn report(&self, name: &str, status: ConsumerStatus) {
        match status {
            ConsumerStatus::Started { queue_wait } => self.metrics.record_started(name, queue_wait),
            ConsumerStatus::Success { duration } => self.metrics.record_success(name, duration),
            ConsumerStatus::Skipped { duration } => self.metrics.record_skipped(name, duration),
            ConsumerStatus::Error { duration } => self.metrics.record_error(name, duration),
        }
    }
}
