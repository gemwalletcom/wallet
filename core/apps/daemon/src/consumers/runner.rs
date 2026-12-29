use std::error::Error;
use std::fmt::{Debug, Display};
use std::sync::Arc;
use std::time::Instant;

use gem_tracing::{error_with_fields, info_with_fields};
use primitives::Chain;
use serde::de::DeserializeOwned;
use services::Services;
use settings::Settings;
use streamer::consumer::MessageConsumer;
use streamer::{Backoff, ConsumerConfig, ConsumerStatusReporter, ShutdownReceiver, StreamConnection, StreamProducer, StreamReader, run_consumer};

use crate::consumers::{consumer_config, reader_config, stream_connection, stream_retry};

#[derive(Clone)]
pub struct ChainConsumerRunner {
    pub services: Services,
    settings: Settings,
    connection: StreamConnection,
    pub config: ConsumerConfig,
    shutdown: ShutdownReceiver,
    reporter: Arc<dyn ConsumerStatusReporter>,
    queue: streamer::QueueName,
}

impl ChainConsumerRunner {
    pub async fn new(services: Services, queue: streamer::QueueName, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let settings = services.settings().as_ref().clone();
        let connection = stream_connection(&settings.rabbitmq, queue.to_string(), &shutdown).await?;
        let config = consumer_config(&settings.consumer);
        Ok(Self {
            services,
            settings,
            connection,
            config,
            shutdown,
            reporter,
            queue,
        })
    }

    async fn stream_reader(&self) -> Result<StreamReader, Box<dyn Error + Send + Sync>> {
        let config = reader_config(&self.settings.rabbitmq, self.connection.name().to_string());
        StreamReader::from_connection(&self.connection, config).await
    }

    pub async fn stream_producer(&self) -> Result<StreamProducer, Box<dyn Error + Send + Sync>> {
        let rabbitmq = &self.settings.rabbitmq;
        StreamProducer::from_connection(&self.connection, stream_retry(&rabbitmq.retry), rabbitmq.maxbytes, rabbitmq.maxmessagebytes, self.shutdown.clone()).await
    }

    pub fn name(&self, chain: Chain) -> String {
        format!("{}.{}", self.queue, chain.as_ref())
    }

    pub async fn consume<P, C, R>(self, chain: Chain, consumer: C) -> Result<(), Box<dyn Error + Send + Sync>>
    where
        P: DeserializeOwned + Debug + Display + Send + 'static,
        C: MessageConsumer<P, R> + Send + 'static,
        R: Debug,
    {
        let name = self.name(chain);
        let reader = self.stream_reader().await?;
        run_consumer::<P, C, R>(&name, reader, self.queue, Some(chain.as_ref()), consumer, self.config, self.shutdown, self.reporter).await
    }

    pub async fn run<F, Fut>(self, f: F) -> Result<(), Box<dyn Error + Send + Sync>>
    where
        F: Fn(Self, Chain) -> Fut + Clone + Send + 'static,
        Fut: std::future::Future<Output = Result<(), Box<dyn Error + Send + Sync>>> + Send + 'static,
    {
        self.run_for_chains(Chain::all(), f).await
    }

    pub async fn run_for_chains<F, Fut>(self, chains: Vec<Chain>, f: F) -> Result<(), Box<dyn Error + Send + Sync>>
    where
        F: Fn(Self, Chain) -> Fut + Clone + Send + 'static,
        Fut: std::future::Future<Output = Result<(), Box<dyn Error + Send + Sync>>> + Send + 'static,
    {
        info_with_fields!("running consumer", consumer = self.queue.to_string(), chains = chains.len());
        let retry = stream_retry(&self.settings.consumer.restart);
        let retries = self.config.retries;
        let queue = self.queue.to_string();

        let mut set = tokio::task::JoinSet::new();
        for chain in chains {
            let runner = self.clone();
            let f = f.clone();
            let queue = queue.clone();
            let mut backoff = Backoff::new(retry.clone());
            set.spawn(async move {
                loop {
                    let started = Instant::now();
                    match f(runner.clone(), chain).await {
                        Ok(()) => return Ok(()),
                        Err(error) => {
                            let delay = backoff.failed(started.elapsed());
                            error_with_fields!("consumer chain error", &*error, consumer = queue.as_str(), chain = chain.as_ref(), attempt = backoff.failures());
                            if backoff.failures() >= retries {
                                return Err(error);
                            }
                            if crate::shutdown::sleep_or_shutdown(delay, &runner.shutdown).await {
                                return Ok(());
                            }
                        }
                    }
                }
            });
        }

        while let Some(joined) = set.join_next().await {
            match joined {
                Ok(Ok(())) => {}
                Ok(Err(err)) => return Err(err),
                Err(join_err) => return Err(Box::new(join_err)),
            }
        }
        Ok(())
    }
}
