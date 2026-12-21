use std::error::Error;
use std::sync::Arc;

use cacher::{AccessTokenCacherClient, AssetCatalogCacher, CacherClient};
use fiat::{FiatProvider, FiatProviderFactory};
use prices::FiatRatesProvider;
use primitives::{AccessTokenCacher, FiatProviderName};
use settings::Settings;
use streamer::{ShutdownReceiver, StreamProducer};

use super::repository::{PostgresRepository, Repository};
use super::{FiatAssetsUpdater, FiatClient, FiatMetrics, FiatRatesUpdater, FiatWebhookConsumer};
use crate::Services;
use crate::prices::PriceClient;

#[derive(Clone)]
pub struct FiatJobs {
    repository: Arc<dyn Repository>,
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
        FiatAssetsUpdater::new(self.repository.clone(), providers, self.asset_catalog.clone())
    }
}

impl Services {
    pub async fn fiat(&self, stream_producer: StreamProducer) -> Result<FiatClient, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        let providers = self.fiat_providers(fiat_access_token_cacher(cacher.clone()));
        Ok(FiatClient::new(
            self.fiat_repository(),
            self.config(),
            cacher.clone(),
            Arc::new(cacher),
            providers,
            self.ip_address_provider().await?,
            Arc::new(stream_producer),
            self.asset_catalog().await?,
        ))
    }

    pub async fn fiat_access_token_cacher(&self) -> Result<Arc<dyn AccessTokenCacher>, Box<dyn Error + Send + Sync>> {
        Ok(fiat_access_token_cacher(self.cacher().await?))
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
        Ok(FiatWebhookConsumer::new(self.fiat_repository(), providers, Arc::new(stream_producer), metrics))
    }

    pub async fn fiat_jobs(&self) -> Result<FiatJobs, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        let repository = self.fiat_repository();
        let enabled_providers = repository.get_fiat_providers().await?.into_iter().filter(|provider| provider.enabled).map(|provider| provider.id).collect();
        Ok(FiatJobs {
            repository,
            settings: self.settings(),
            price_client: self.prices(cacher.clone()),
            access_token_cacher: self.fiat_access_token_cacher().await?,
            asset_catalog: Arc::new(cacher),
            enabled_providers,
        })
    }
}

fn fiat_access_token_cacher(cacher: CacherClient) -> Arc<dyn AccessTokenCacher> {
    Arc::new(AccessTokenCacherClient::new(cacher, FiatProviderName::Transak.as_ref()))
}
