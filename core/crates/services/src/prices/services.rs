use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use coingecko::CoinGeckoClient;
use config_keys::{ConfigKey, ConfigParamKey};
use prices::{PriceAssetsProvider, PriceProvider, PriceProviderConfig, PriceProviders, build_price_providers};
use primitives::{ChartTimeframe, DateTime};
use streamer::{StreamProducer, StreamProducerQueue};

use super::repository::{PostgresRepository, Repository};
use super::{
    AssetsProviders, ChartClient, ChartsHistoryConfig, ChartsHistoryUpdater, ChartsUpdater, FetchPricesConsumer, FetchPricesMetadataConsumer, MarketsClient, MarketsUpdater, MissingPricesPublisher, ObservedPricesConfig,
    ObservedPricesUpdater, PortfolioClient, PriceAlertClient, PriceClient, PricesCleanupUpdater, PricesUpdater, StorePricesConsumer,
};
use crate::{ConfigCacher, Services};

#[derive(Clone)]
pub struct PriceJobs {
    repository: Arc<dyn Repository>,
    cacher: CacherClient,
    config: Arc<ConfigCacher>,
    price_client: PriceClient,
    markets_client: MarketsClient,
    coingecko: CoinGeckoClient,
    providers: AssetsProviders,
    enabled_providers: Vec<PriceProvider>,
    assets_producer: Arc<dyn StreamProducerQueue>,
    prices_producer: Arc<dyn StreamProducerQueue>,
}

impl PriceJobs {
    pub fn config(&self) -> Arc<ConfigCacher> {
        self.config.clone()
    }

    pub fn enabled_providers(&self) -> &[PriceProvider] {
        &self.enabled_providers
    }

    pub fn provider(&self, kind: PriceProvider) -> Arc<dyn PriceAssetsProvider> {
        self.providers[&kind].clone()
    }

    pub fn assets_updater(&self, kind: PriceProvider) -> PricesUpdater {
        PricesUpdater::new(self.provider(kind), self.repository.clone(), self.price_client.clone(), self.assets_producer.clone())
    }

    pub fn prices_updater(&self, kind: PriceProvider) -> PricesUpdater {
        PricesUpdater::new(self.provider(kind), self.repository.clone(), self.price_client.clone(), self.prices_producer.clone())
    }

    pub async fn publish_assets_metadata(&self, kind: PriceProvider) -> Result<usize, Box<dyn Error + Send + Sync>> {
        self.assets_updater(kind).publish_assets_metadata(&self.cacher, &self.config).await
    }

    pub async fn update_observed_prices(&self) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let observed_config = ObservedPricesConfig {
            max_assets: self.config.get_usize(ConfigKey::PriceObservedMaxAssets).await?,
            min_observers: self.config.get_usize(ConfigKey::PriceObservedMinObservers).await?,
            primary_price_max_age: self.config.get_duration(ConfigKey::PricePrimaryMaxAge).await?,
        };
        ObservedPricesUpdater::new(self.cacher.clone(), self.repository.clone(), self.price_client.clone(), self.providers.clone(), self.prices_producer.clone(), observed_config)
            .update()
            .await
    }

    pub fn missing_prices_publisher(&self) -> MissingPricesPublisher {
        MissingPricesPublisher::new(self.repository.clone(), self.prices_producer.clone())
    }

    pub fn cleanup_updater(&self, kind: PriceProvider) -> PricesCleanupUpdater {
        PricesCleanupUpdater::new(self.repository.clone(), self.cacher.clone(), self.config.clone(), kind)
    }

    pub fn charts_history_updater(&self, kind: PriceProvider, config: ChartsHistoryConfig) -> ChartsHistoryUpdater {
        ChartsHistoryUpdater::new(self.provider(kind), self.repository.clone(), self.cacher.clone(), config)
    }

    pub fn markets_updater(&self) -> MarketsUpdater {
        MarketsUpdater::new(self.markets_client.clone(), self.coingecko.clone())
    }

    pub async fn aggregate_charts(&self, timeframe: ChartTimeframe) -> Result<usize, Box<dyn Error + Send + Sync>> {
        ChartsUpdater::new(self.price_client.clone()).aggregate_charts(timeframe).await
    }

    pub async fn delete_expired_charts(&self, timeframe: ChartTimeframe) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let retention = self.config.get_duration(charts_retention_key(timeframe)).await?;
        let before = DateTime::now() - retention;
        ChartsUpdater::new(self.price_client.clone()).delete_charts(timeframe, before).await
    }
}

fn charts_retention_key(timeframe: ChartTimeframe) -> ConfigKey {
    match timeframe {
        ChartTimeframe::Raw => ConfigKey::PriceChartsRetentionRaw,
        ChartTimeframe::Hourly => ConfigKey::PriceChartsRetentionHourly,
        ChartTimeframe::Daily => ConfigKey::PriceChartsRetentionDaily,
    }
}

impl Services {
    pub fn price_providers(&self, providers: impl IntoIterator<Item = PriceProvider>) -> PriceProviders {
        let prices = &self.settings.prices;
        build_price_providers(
            &PriceProviderConfig {
                coingecko: prices.coingecko.remote_provider_config(),
                pyth: prices.pyth.remote_provider_config(),
                jupiter: prices.jupiter.remote_provider_config(),
                defillama: prices.defillama.remote_provider_config(),
                tonapi: prices.tonapi.remote_provider_config(),
                stonfi: prices.stonfi.remote_provider_config(),
                hypercore: prices.hypercore.remote_provider_config(),
            },
            providers,
        )
    }

    pub fn prices(&self, cacher: CacherClient) -> PriceClient {
        PriceClient::new(self.prices_repository(), self.config(), Arc::new(cacher))
    }

    pub fn charts(&self, cacher: CacherClient) -> ChartClient {
        ChartClient::new(self.prices_repository(), self.config(), Arc::new(self.price_providers(PriceProvider::all())), Arc::new(cacher.clone()), Arc::new(cacher))
    }

    pub fn markets(&self, cacher: CacherClient) -> MarketsClient {
        MarketsClient::new(self.prices_repository(), Arc::new(cacher))
    }

    pub fn price_alerts(&self) -> PriceAlertClient {
        PriceAlertClient::new(self.prices_repository())
    }

    pub fn portfolio(&self) -> PortfolioClient {
        PortfolioClient::new(self.prices_repository(), self.config())
    }

    pub(crate) fn prices_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }

    pub async fn fetch_prices_consumer(&self) -> Result<FetchPricesConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchPricesConsumer {
            price_client: self.prices(self.cacher().await?),
            providers: self.price_providers(PriceProvider::all()),
        })
    }

    pub async fn fetch_prices_metadata_consumer(&self) -> Result<FetchPricesMetadataConsumer, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        Ok(FetchPricesMetadataConsumer {
            repository: self.prices_repository(),
            cooldowns: self.cacher().await?,
            providers: self.price_providers(PriceProvider::all()),
            retry_interval: config.get_duration(ConfigKey::PriceMetadataRetryInterval).await?,
            missing_cooldown: config.get_duration(ConfigKey::PriceMissingCooldown).await?,
            metadata_durations: config.get_param_durations(PriceProvider::all(), ConfigParamKey::PriceProviderAssetsMetadataDuration).await?,
        })
    }

    pub async fn store_prices_consumer(&self) -> Result<StorePricesConsumer, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        Ok(StorePricesConsumer::new(
            self.prices(self.cacher().await?),
            config.get_duration(ConfigKey::PricePrimaryMaxAge).await?,
            config.get_duration(ConfigKey::PriceOutdated).await?,
        ))
    }

    pub async fn price_jobs(&self, assets_producer: StreamProducer, prices_producer: StreamProducer) -> Result<PriceJobs, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        let repository = self.prices_repository();
        let enabled_providers: Vec<PriceProvider> = repository.get_price_providers().await?.into_iter().filter(|provider| provider.enabled).map(|provider| provider.provider).collect();
        Ok(PriceJobs {
            repository,
            providers: Arc::new(self.price_providers(enabled_providers.iter().copied())),
            price_client: self.prices(cacher.clone()),
            markets_client: self.markets(cacher.clone()),
            coingecko: CoinGeckoClient::new(self.settings.prices.coingecko.remote_provider_config()),
            config: self.config(),
            cacher,
            enabled_providers,
            assets_producer: Arc::new(assets_producer),
            prices_producer: Arc::new(prices_producer),
        })
    }
}
