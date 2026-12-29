use std::error::Error;
use std::sync::Arc;

use futures::future;
use nft::NFTChain;
use primitives::{AssetId, BalanceHistorySource, Chain, PriceId};
use services::Services;
use services::assets::AssetMetrics;
use settings::Settings;
use streamer::{
    ChainAddressPayload, ConsumerConfig, ConsumerStatusReporter, FetchAssetAssociationsPayload, FetchAssetsPayload, FetchBlocksPayload, FetchListPayload, FetchNFTAssetPayload, FetchPricesPayload, FetchTransactionsPayload, QueueName,
    ShutdownReceiver, StreamProducer, StreamReader, run_consumer,
};

use crate::consumers::runner::ChainConsumerRunner;
use crate::consumers::{consumer_config, consumer_user_agent, reader_config, reader_for_queue, run_queue, stream_connection, stream_retry};
use crate::model::{IndexerConsumer, IndexerService};

pub async fn run_consumer_indexer(
    settings: Settings,
    service: IndexerService,
    shutdown: ShutdownReceiver,
    reporter: Arc<dyn ConsumerStatusReporter>,
    metrics: Arc<dyn AssetMetrics>,
    only: Option<IndexerConsumer>,
) -> Result<(), Box<dyn Error + Send + Sync>> {
    use IndexerConsumer::*;

    let services = Services::new(Arc::new(settings))?;

    let selected = match only {
        Some(consumer) if service.consumers().contains(&consumer) => vec![consumer],
        Some(consumer) => return Err(format!("Indexer consumer {} does not belong to {}", consumer.as_ref(), service.as_ref()).into()),
        None => service.consumers().to_vec(),
    };

    let handles: Vec<_> = selected
        .into_iter()
        .map(|kind| {
            let services = services.clone();
            let shutdown = shutdown.clone();
            let reporter = reporter.clone();
            let metrics = metrics.clone();
            tokio::spawn(async move {
                match kind {
                    FetchBlocks => run_fetch_blocks(services, shutdown, reporter).await,
                    FetchAssets => run_fetch_assets(services, shutdown, reporter, metrics).await,
                    FetchAssetStatus => run_fetch_asset_status(services, shutdown, reporter, metrics).await,
                    FetchAssetAssociations => run_fetch_asset_associations(services, shutdown, reporter).await,
                    FetchLists => run_fetch_lists(services, shutdown, reporter).await,
                    FetchPrices => run_fetch_prices(services, shutdown, reporter).await,
                    FetchPricesMetadata => run_fetch_prices_metadata(services, shutdown, reporter).await,
                    FetchTokenAssociations => run_fetch_token_associations(services, shutdown, reporter, metrics).await,
                    FetchCoinAssociations => run_fetch_coin_associations(services, shutdown, reporter).await,
                    FetchBalanceChanges => run_fetch_balance_changes(services, shutdown, reporter).await,
                    FetchNftAssociations => run_fetch_nft_associations(services, shutdown, reporter).await,
                    FetchNftAssets => run_fetch_nft_assets(services, shutdown, reporter).await,
                    FetchAddressTransactions => run_fetch_transaction_associations(services, shutdown, reporter).await,
                    FetchTransactions => run_fetch_transactions(services, shutdown, reporter).await,
                }
            })
        })
        .collect();

    for handle in future::join_all(handles).await {
        handle??;
    }
    Ok(())
}

async fn run_fetch_asset_associations(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.fetch_asset_associations_consumer();
    run_queue::<FetchAssetAssociationsPayload, _, usize>(&services, QueueName::FetchAssetAssociations, consumer, shutdown, reporter).await
}

async fn run_fetch_blocks(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let mut runner = ChainConsumerRunner::new(services, QueueName::FetchBlocks, shutdown, reporter).await?;
    runner.config.skip_on_error = false;
    runner
        .run(|runner, chain| async move {
            let consumer = runner.services.fetch_blocks_consumer(chain, &consumer_user_agent(&runner.name(chain)), runner.stream_producer().await?);
            runner.consume::<FetchBlocksPayload, _, usize>(chain, consumer).await
        })
        .await
}

async fn run_fetch_assets(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn AssetMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let settings = services.settings();
    let queue = QueueName::FetchAssets;
    let name = queue.to_string();
    let connection = stream_connection(&settings.rabbitmq, name.clone(), &shutdown).await?;
    let reader = StreamReader::from_connection(&connection, reader_config(&settings.rabbitmq, name.clone())).await?;
    let stream_producer = StreamProducer::from_connection(&connection, stream_retry(&settings.rabbitmq.retry), settings.rabbitmq.maxbytes, settings.rabbitmq.maxmessagebytes, shutdown.clone()).await?;
    let consumer = services.fetch_assets_consumer(&consumer_user_agent(&name), stream_producer, metrics).await?;
    run_consumer::<FetchAssetsPayload, _, usize>(&name, reader, queue, None, consumer, consumer_config(&settings.consumer), shutdown, reporter).await
}

async fn run_fetch_asset_status(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn AssetMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.fetch_asset_status_consumer(metrics).await?;
    run_queue::<AssetId, _, bool>(&services, QueueName::FetchAssetStatus, consumer, shutdown, reporter).await
}

async fn run_fetch_lists(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.fetch_list_consumer();
    run_queue::<FetchListPayload, _, u32>(&services, QueueName::FetchLists, consumer, shutdown, reporter).await
}

async fn run_fetch_prices_metadata(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let settings = services.settings();
    let queue = QueueName::FetchPricesMetadata;
    let (name, reader) = reader_for_queue(&settings, &queue, &shutdown).await?;
    let consumer = services.fetch_prices_metadata_consumer().await?;
    let config = ConsumerConfig {
        skip_on_error: true,
        ..consumer_config(&settings.consumer)
    };
    run_consumer::<PriceId, _, usize>(&name, reader, queue, None, consumer, config, shutdown, reporter).await
}

async fn run_fetch_prices(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.fetch_prices_consumer().await?;
    run_queue::<FetchPricesPayload, _, usize>(&services, QueueName::FetchPrices, consumer, shutdown, reporter).await
}

async fn run_fetch_token_associations(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn AssetMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    ChainConsumerRunner::new(services, QueueName::FetchTokenAssociations, shutdown, reporter)
        .await?
        .run(move |runner, chain| {
            let metrics = metrics.clone();
            async move {
                let consumer = runner
                    .services
                    .fetch_token_addresses_consumer(chain, &consumer_user_agent(&runner.name(chain)), runner.stream_producer().await?, metrics)
                    .await?;
                runner.consume::<ChainAddressPayload, _, usize>(chain, consumer).await
            }
        })
        .await
}

async fn run_fetch_coin_associations(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    ChainConsumerRunner::new(services, QueueName::FetchCoinAssociations, shutdown, reporter)
        .await?
        .run(|runner, chain| async move {
            let consumer = runner.services.fetch_coin_addresses_consumer(chain, &consumer_user_agent(&runner.name(chain))).await?;
            runner.consume::<ChainAddressPayload, _, String>(chain, consumer).await
        })
        .await
}

async fn run_fetch_balance_changes(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let chains = Chain::all().into_iter().filter(|chain| chain.balance_history_source() == Some(BalanceHistorySource::Endpoint)).collect();
    ChainConsumerRunner::new(services, QueueName::FetchBalanceChanges, shutdown, reporter)
        .await?
        .run_for_chains(chains, |runner, chain| async move {
            let consumer = runner.services.fetch_balance_changes_consumer(chain, &consumer_user_agent(&runner.name(chain)));
            runner.consume::<ChainAddressPayload, _, usize>(chain, consumer).await
        })
        .await
}

async fn run_fetch_nft_associations(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let chains: Vec<Chain> = NFTChain::all().into_iter().map(Into::into).collect();
    ChainConsumerRunner::new(services, QueueName::FetchNftAssociations, shutdown, reporter)
        .await?
        .run_for_chains(chains, |runner, chain| async move {
            let consumer = runner.services.fetch_nft_assets_addresses_consumer().await?;
            runner.consume::<ChainAddressPayload, _, usize>(chain, consumer).await
        })
        .await
}

async fn run_fetch_nft_assets(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.fetch_nft_asset_consumer().await?;
    run_queue::<FetchNFTAssetPayload, _, usize>(&services, QueueName::FetchNFTCollectionAssets, consumer, shutdown, reporter).await
}

async fn run_fetch_transaction_associations(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    ChainConsumerRunner::new(services, QueueName::FetchAddressTransactions, shutdown, reporter)
        .await?
        .run(|runner, chain| async move {
            let consumer = runner.services.fetch_address_transactions_consumer(chain, &consumer_user_agent(&runner.name(chain)), runner.stream_producer().await?).await?;
            runner.consume::<ChainAddressPayload, _, usize>(chain, consumer).await
        })
        .await
}

async fn run_fetch_transactions(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    ChainConsumerRunner::new(services, QueueName::FetchTransactions, shutdown, reporter)
        .await?
        .run(|runner, chain| async move {
            let consumer = runner.services.fetch_transaction_consumer(chain, &consumer_user_agent(&runner.name(chain)), runner.stream_producer().await?).await?;
            runner.consume::<FetchTransactionsPayload, _, usize>(chain, consumer).await
        })
        .await
}
