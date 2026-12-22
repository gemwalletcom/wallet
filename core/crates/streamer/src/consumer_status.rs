use std::time::Duration;

use async_trait::async_trait;

#[async_trait]
pub trait ConsumerStatusReporter: Send + Sync {
    async fn report(&self, name: &str, status: ConsumerStatus);
}

pub enum ConsumerStatus {
    Started { queue_wait: Option<Duration> },
    Success { duration: Duration },
    Skipped { duration: Duration },
    Error { duration: Duration },
}
