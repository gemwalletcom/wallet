use std::{
    error::Error,
    fmt::Display,
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

use crate::{ConsumerStatus, ConsumerStatusReporter, QueueName, ShutdownReceiver, StreamMessage, StreamReader};
use gem_tracing::{DurationMs, error_with_fields, info_with_fields};
use primitives::unix_seconds;
use serde::Deserialize;
use tokio;

#[derive(Clone)]
pub struct ConsumerConfig {
    pub timeout_on_error: Duration,
    pub skip_on_error: bool,
    pub delay: Duration,
    pub retries: u32,
}

enum ConsumeResult<R> {
    Consumed(R),
    Skipped,
    Error(Box<dyn Error + Send + Sync>),
}

pub trait MessageConsumer<P, R> {
    fn consume(&self, payload: P) -> impl Future<Output = Result<R, Box<dyn Error + Send + Sync>>> + Send;
    fn should_consume(&self, payload: &P) -> impl Future<Output = Result<bool, Box<dyn Error + Send + Sync>>> + Send;
}

pub async fn run_consumer<P, C, R>(
    name: &str,
    mut stream_reader: StreamReader,
    queue_name: QueueName,
    routing_key: Option<&str>,
    consumer: C,
    config: ConsumerConfig,
    shutdown: ShutdownReceiver,
    reporter: Arc<dyn ConsumerStatusReporter>,
) -> Result<(), Box<dyn Error + Send + Sync>>
where
    P: Send + Display + 'static,
    C: MessageConsumer<P, R> + Send + 'static,
    R: std::fmt::Debug,
    for<'a> P: Deserialize<'a> + std::fmt::Debug,
{
    if routing_key.is_none() {
        info_with_fields!("running consumer", consumer = queue_name.to_string());
    }
    stream_reader.read::<P, _, _>(queue_name, routing_key, |message| consume_message(name, &consumer, &config, &reporter, message), shutdown).await
}

async fn consume_message<P, C, R>(name: &str, consumer: &C, config: &ConsumerConfig, reporter: &Arc<dyn ConsumerStatusReporter>, message: StreamMessage<P>) -> Result<(), Box<dyn Error + Send + Sync>>
where
    P: Send + Display + 'static,
    C: MessageConsumer<P, R> + Send + 'static,
    R: std::fmt::Debug,
    for<'a> P: Deserialize<'a> + std::fmt::Debug,
{
    let StreamMessage { payload, published_at } = message;
    let payload_display = payload.to_string();
    info_with_fields!("processing", consumer = name, payload = payload_display.as_str());
    let start = Instant::now();
    let queue_wait = match published_at {
        Some(timestamp) => Some(Duration::from_secs(unix_seconds()?.saturating_sub(timestamp))),
        None => None,
    };
    reporter.report(name, ConsumerStatus::Started { queue_wait }).await;
    let result = match consumer.should_consume(&payload).await {
        Ok(true) => match consumer.consume(payload).await {
            Ok(r) => ConsumeResult::Consumed(r),
            Err(error) => ConsumeResult::Error(error),
        },
        Ok(false) => ConsumeResult::Skipped,
        Err(error) => ConsumeResult::Error(error),
    };

    match result {
        ConsumeResult::Consumed(value) => {
            let duration = start.elapsed();
            let result_str = format!("{:?}", value);
            info_with_fields!("processed", consumer = name, payload = payload_display.as_str(), result = result_str, duration = DurationMs(duration));
            reporter.report(name, ConsumerStatus::Success { duration }).await;
            if !config.delay.is_zero() {
                tokio::time::sleep(config.delay).await;
            }
            Ok(())
        }
        ConsumeResult::Skipped => {
            let duration = start.elapsed();
            info_with_fields!("skipped", consumer = name, payload = payload_display.as_str(), duration = DurationMs(duration));
            reporter.report(name, ConsumerStatus::Skipped { duration }).await;
            Ok(())
        }
        ConsumeResult::Error(e) => {
            let duration = start.elapsed();
            error_with_fields!("failed", &*e, consumer = name, payload = payload_display.as_str(), duration = DurationMs(duration));
            reporter.report(name, ConsumerStatus::Error { duration }).await;
            if !config.timeout_on_error.is_zero() {
                tokio::time::sleep(config.timeout_on_error).await;
            }
            if config.skip_on_error { Ok(()) } else { Err(e) }
        }
    }
}
