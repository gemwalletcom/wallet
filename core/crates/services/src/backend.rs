use std::error::Error;
use std::sync::Arc;

use cacher::{AssetCatalogCacher, CacherClient};
use chain_providers::ChainProviders;
use primitives::Chain;
use settings::Settings;
use storage::{Database, DatabaseError};
use streamer::{Retry, ShutdownReceiver, StreamProducer, StreamProducerConfig};
use tokio::sync::OnceCell;

use crate::ConfigCacher;
use crate::assets::AssetCatalogClient;

#[derive(Clone)]
pub struct Services {
    pub(crate) settings: Arc<Settings>,
    database: Database,
    config: Arc<ConfigCacher>,
    cacher: Arc<OnceCell<CacherClient>>,
    asset_catalog: Arc<OnceCell<Arc<AssetCatalogClient>>>,
}

impl Services {
    pub fn new(settings: Arc<Settings>) -> Result<Self, DatabaseError> {
        let database = Database::new(&settings.postgres.url, settings.postgres.pool)?;
        let config = Arc::new(ConfigCacher::new(Arc::new(crate::config::repository::PostgresRepository::new(database.clone()))));
        Ok(Self {
            settings,
            database,
            config,
            cacher: Arc::new(OnceCell::new()),
            asset_catalog: Arc::new(OnceCell::new()),
        })
    }

    pub fn settings(&self) -> Arc<Settings> {
        self.settings.clone()
    }

    pub fn database(&self) -> Database {
        self.database.clone()
    }

    pub fn config(&self) -> Arc<ConfigCacher> {
        self.config.clone()
    }

    pub async fn cacher(&self) -> Result<CacherClient, Box<dyn Error + Send + Sync>> {
        Ok(self.cacher.get_or_try_init(|| CacherClient::new(&self.settings.redis.url, self.config())).await?.clone())
    }

    pub(crate) async fn asset_catalog(&self) -> Result<Arc<AssetCatalogClient>, Box<dyn Error + Send + Sync>> {
        let client = self
            .asset_catalog
            .get_or_try_init(|| async {
                let cacher: Arc<dyn AssetCatalogCacher> = Arc::new(self.cacher().await?);
                Ok::<_, Box<dyn Error + Send + Sync>>(Arc::new(AssetCatalogClient::new(self.assets_repository(), cacher, self.config())))
            })
            .await?;
        Ok(client.clone())
    }

    pub async fn stream_producer(&self, name: &str, shutdown: ShutdownReceiver) -> Result<StreamProducer, Box<dyn Error + Send + Sync>> {
        let rabbitmq = &self.settings.rabbitmq;
        let config = StreamProducerConfig::new(rabbitmq.url.clone(), Retry::new(rabbitmq.retry.delay, rabbitmq.retry.timeout), rabbitmq.maxbytes, rabbitmq.maxmessagebytes);
        StreamProducer::new(&config, name, shutdown).await
    }

    pub fn chain_providers(&self, user_agent: &str) -> ChainProviders {
        ChainProviders::from_settings(&self.settings, user_agent)
    }

    pub fn chain_providers_for(&self, chain: Chain, user_agent: &str) -> ChainProviders {
        ChainProviders::for_chain(chain, &self.settings, user_agent)
    }
}
