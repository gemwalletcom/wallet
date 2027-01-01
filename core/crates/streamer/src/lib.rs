pub mod connection;
pub mod consumer;
pub mod consumer_status;
pub mod exchange;
pub mod payload;
pub mod queue;
pub mod steam_producer_queue;
pub mod stream_producer;
pub mod stream_reader;

use std::error::Error;
use std::future::Future;
use std::time::Duration;

use gem_retry::{Backoff, Retry};
use gem_tracing::info_with_fields;
use job_runner::sleep_or_shutdown;
use tokio::sync::watch;
use tokio::time::timeout;

pub fn no_shutdown() -> ShutdownReceiver {
    let (sender, receiver) = watch::channel(false);
    std::mem::forget(sender);
    receiver
}

pub async fn with_retry<F, Fut, T>(retry: &Retry, name: &str, shutdown: &ShutdownReceiver, mut f: F) -> Result<Option<T>, Box<dyn Error + Send + Sync>>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, Box<dyn Error + Send + Sync>>>,
{
    let mut backoff = Backoff::new(retry.clone());
    loop {
        if *shutdown.borrow() {
            return Ok(None);
        }
        match timeout(retry.timeout, f()).await.unwrap_or_else(|elapsed| Err(elapsed.into())) {
            Ok(result) => {
                if backoff.failures() > 0 {
                    info_with_fields!("rabbitmq reconnected", connection = name, attempt = backoff.failures() + 1);
                }
                return Ok(Some(result));
            }
            Err(error) => {
                let delay = backoff.failed(Duration::ZERO);
                info_with_fields!("rabbitmq reconnect retry", connection = name, attempt = backoff.failures(), delay_secs = delay.as_secs(), error = error.to_string());
                if sleep_or_shutdown(delay, shutdown).await {
                    return Ok(None);
                }
            }
        }
    }
}

pub use connection::StreamConnection;
pub use consumer::ConsumerConfig;
pub use consumer::run_consumer;
pub use consumer_status::{ConsumerStatus, ConsumerStatusReporter};
pub use exchange::ExchangeName;
pub use job_runner::ShutdownReceiver;
pub use lapin::ExchangeKind;
pub use payload::*;
pub use primitives::AssetId;
pub use push_notification::{FailedNotification, GorushNotification, GorushNotifications, PushErrorLog, PushNotification, PushNotificationTypes};
pub use queue::QueueName;
pub use steam_producer_queue::StreamProducerQueue;
pub use stream_producer::{StreamProducer, StreamProducerConfig};
pub use stream_reader::{StreamMessage, StreamReader, StreamReaderConfig};

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn test_with_retry() {
        let mut attempts = 0;
        let connected = with_retry(&Retry::new(Duration::from_secs(1), Duration::from_secs(30)), "queue", &no_shutdown(), || {
            attempts += 1;
            let attempt = attempts;
            async move {
                match attempt {
                    1 => std::future::pending().await,
                    2 => Err("refused".into()),
                    _ => Ok(attempt),
                }
            }
        })
        .await
        .unwrap();

        assert_eq!(connected, Some(3));
    }
}
