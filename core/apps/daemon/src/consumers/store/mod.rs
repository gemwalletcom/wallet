use std::error::Error;
use std::sync::Arc;

use primitives::TransactionId;
use services::Services;
use services::transactions::TransactionStoreMetrics;
use settings::Settings;
use streamer::{ConsumerStatusReporter, PricesPayload, QueueName, ShutdownReceiver, TransactionsPayload, WalletStreamPayload};

use crate::consumers::run_queue;
use crate::consumers::runner::ChainConsumerRunner;

pub async fn run_consumer_store(settings: Settings, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn TransactionStoreMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings))?;

    tokio::try_join!(
        run_store_transactions(services.clone(), shutdown.clone(), reporter.clone(), metrics),
        run_store_prices(services.clone(), shutdown.clone(), reporter.clone()),
        run_store_pending_transactions(services.clone(), shutdown.clone(), reporter.clone()),
        run_store_transactions_swaps(services.clone(), shutdown.clone(), reporter.clone()),
        run_store_transactions_perpetuals(services.clone(), shutdown.clone(), reporter.clone()),
        run_wallet_stream(services.clone(), shutdown.clone(), reporter.clone()),
    )?;

    Ok(())
}

async fn run_store_transactions(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn TransactionStoreMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    ChainConsumerRunner::new(services, QueueName::StoreTransactions, shutdown, reporter)
        .await?
        .run(move |runner, chain| {
            let metrics = metrics.clone();
            async move {
                let consumer = runner.services.store_transactions_consumer(runner.stream_producer().await?, metrics).await?;
                runner.consume::<TransactionsPayload, _, usize>(chain, consumer).await
            }
        })
        .await
}

async fn run_store_prices(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.store_prices_consumer().await?;
    run_queue::<PricesPayload, _, usize>(&services, QueueName::StorePrices, consumer, shutdown, reporter).await
}

async fn run_wallet_stream(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.wallet_stream_consumer().await?;
    run_queue::<WalletStreamPayload, _, usize>(&services, QueueName::WalletStreamEvents, consumer, shutdown, reporter).await
}

async fn run_store_pending_transactions(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.store_pending_transactions_consumer().await?;
    run_queue::<TransactionId, _, usize>(&services, QueueName::StorePendingTransactions, consumer, shutdown, reporter).await
}

async fn run_store_transactions_swaps(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.store_transactions_swaps_consumer();
    run_queue::<TransactionId, _, usize>(&services, QueueName::StoreTransactionsSwaps, consumer, shutdown, reporter).await
}

async fn run_store_transactions_perpetuals(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.store_transactions_perpetuals_consumer();
    run_queue::<TransactionId, _, usize>(&services, QueueName::StoreTransactionsPerpetuals, consumer, shutdown, reporter).await
}
