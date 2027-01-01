pub mod fiat;
pub mod indexer;
pub mod notifications;
pub mod rewards;
pub mod runner;
pub mod store;
pub mod support;

use std::error::Error;
use std::fmt::{Debug, Display};
use std::sync::Arc;

use gem_reqwest::{Service, service_user_agent};
use serde::de::DeserializeOwned;
use services::Services;
use settings::Settings;
use streamer::consumer::MessageConsumer;
use streamer::{ConsumerConfig, ConsumerStatusReporter, QueueName, ShutdownReceiver, StreamConnection, StreamReader, StreamReaderConfig, run_consumer};
use tokio::task::JoinSet;

pub use fiat::run_consumer_fiat;
pub use indexer::run_consumer_indexer;
pub use rewards::run_consumer_rewards;
pub use store::run_consumer_store;
pub use support::run_consumer_support;

pub fn consumer_user_agent(name: &str) -> String {
    service_user_agent(Service::Consumer, Some(name))
}

pub(crate) fn consumer_config(consumer: &settings::Consumer) -> ConsumerConfig {
    ConsumerConfig {
        timeout_on_error: consumer.error.timeout,
        skip_on_error: consumer.error.skip,
        delay: consumer.delay,
        retries: consumer.error.retries,
    }
}

pub(crate) fn reader_config(rabbitmq: &settings::RabbitMQ, name: String) -> StreamReaderConfig {
    StreamReaderConfig::new(rabbitmq.url.clone(), name, rabbitmq.prefetch, rabbitmq.retry.clone())
}

pub(crate) async fn stream_connection(rabbitmq: &settings::RabbitMQ, name: String, shutdown: &ShutdownReceiver) -> Result<StreamConnection, Box<dyn Error + Send + Sync>> {
    let connection = StreamConnection::new(&rabbitmq.url, name, &rabbitmq.retry, shutdown).await?.ok_or("shutdown during connect")?;
    Ok(connection)
}

pub(crate) async fn reader_for_queue(settings: &Settings, queue: &QueueName, shutdown: &ShutdownReceiver) -> Result<(String, StreamReader), Box<dyn Error + Send + Sync>> {
    let name = queue.to_string();
    let config = reader_config(&settings.rabbitmq, name.clone());
    let reader = StreamReader::new(config, shutdown).await?.ok_or("shutdown during connect")?;
    Ok((name, reader))
}

pub(crate) async fn join_consumers(mut consumers: JoinSet<Result<(), Box<dyn Error + Send + Sync>>>) -> Result<(), Box<dyn Error + Send + Sync>> {
    while let Some(consumer) = consumers.join_next().await {
        consumer??;
    }
    Ok(())
}

pub(crate) async fn run_queue<P, C, R>(services: &Services, queue: QueueName, consumer: C, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>>
where
    P: DeserializeOwned + Debug + Display + Send + 'static,
    C: MessageConsumer<P, R> + Send + 'static,
    R: Debug,
{
    let settings = services.settings();
    let (name, reader) = reader_for_queue(&settings, &queue, &shutdown).await?;
    run_consumer::<P, C, R>(&name, reader, queue, None, consumer, consumer_config(&settings.consumer), shutdown, reporter).await
}
