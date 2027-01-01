use std::error::Error;
use std::sync::Arc;

use cacher::{AccessTokenCacherClient, AssetCatalogCacher};
use config_keys::ConfigKey;
use fiat::{FiatProvider, FiatProviderFactory};
use prices::FiatRatesProvider;
use primitives::{AccessTokenCacher, FiatProviderName};
use settings::Settings;
use streamer::{ShutdownReceiver, StreamProducer};

use super::repository::{PostgresRepository, Repository};
use super::{FiatAssetsUpdater, FiatClient, FiatMetrics, FiatRatesUpdater, FiatWebhookConsumer};
use crate::prices::PriceClient;
use crate::{ConfigCacher, Services};

#[derive(Clone)]
pub struct FiatJobs {
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
    settings: Arc<Settings>,
    price_client: PriceClient,
    access_token_cacher: Arc<dyn AccessTokenCacher>,
    asset_catalog: Arc<dyn AssetCatalogCacher>,
    enabled_providers: Vec<FiatProviderName>,
}

impl FiatJobs {
    pub fn enabled_providers(&self) -> &[FiatProviderName] {
        &self.enabled_providers
    }

    pub fn rates_updater(&self, provider: Arc<dyn FiatRatesProvider>) -> FiatRatesUpdater {
        FiatRatesUpdater::new(provider, self.price_client.clone())
    }

    pub fn assets_updater(&self) -> FiatAssetsUpdater {
        let providers = FiatProviderFactory::new_providers(&self.settings, self.access_token_cacher.clone());
        FiatAssetsUpdater::new(self.repository.clone(), self.config.clone(), providers, self.asset_catalog.clone())
    }
}

impl Services {
    pub async fn fiat(&self, stream_producer: StreamProducer) -> Result<FiatClient, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        let providers = self.fiat_providers(self.fiat_access_token_cacher().await?);
        Ok(FiatClient::new(
            self.fiat_repository(),
            self.config(),
            Arc::new(cacher.clone()),
            Arc::new(cacher),
            providers,
            self.ip_address_provider().await?,
            Arc::new(stream_producer),
            self.asset_catalog().await?,
        ))
    }

    pub async fn fiat_access_token_cacher(&self) -> Result<Arc<dyn AccessTokenCacher>, Box<dyn Error + Send + Sync>> {
        let expiration_margin = self.config().get_duration(ConfigKey::AccessTokenExpirationMargin).await?;
        Ok(Arc::new(AccessTokenCacherClient::new(self.cacher().await?, FiatProviderName::Transak.as_ref(), expiration_margin)))
    }

    pub fn fiat_providers(&self, access_token_cacher: Arc<dyn AccessTokenCacher>) -> Vec<Box<dyn FiatProvider + Send + Sync>> {
        FiatProviderFactory::new_providers(&self.settings, access_token_cacher)
    }

    pub(crate) fn fiat_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }

    pub async fn fiat_webhook_consumer(&self, name: &str, shutdown: ShutdownReceiver, metrics: Arc<dyn FiatMetrics>) -> Result<FiatWebhookConsumer, Box<dyn Error + Send + Sync>> {
        let stream_producer = self.stream_producer(&format!("{name}_producer"), shutdown).await?;
        let providers = self.fiat_providers(self.fiat_access_token_cacher().await?);
        Ok(FiatWebhookConsumer::new(self.fiat_repository(), providers, Arc::new(stream_producer), metrics, self.settings.fiat.timeout))
    }

    pub async fn fiat_jobs(&self) -> Result<FiatJobs, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        let repository = self.fiat_repository();
        let enabled_providers = repository.get_fiat_providers().await?.into_iter().filter(|provider| provider.enabled).map(|provider| provider.id).collect();
        Ok(FiatJobs {
            repository,
            config: self.config(),
            settings: self.settings(),
            price_client: self.prices(cacher.clone()),
            access_token_cacher: self.fiat_access_token_cacher().await?,
            asset_catalog: Arc::new(cacher),
            enabled_providers,
        })
    }
}
