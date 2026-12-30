use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use config_keys::ConfigKey;
use primitives::Chain;
use streamer::StreamProducer;

use super::repository::{PostgresRepository, Repository};
use super::{FetchBalanceChangesConsumer, PortfolioClient};
use crate::Services;

impl Services {
    pub async fn portfolio(&self, throttle: CacherClient, stream_producer: StreamProducer) -> Result<PortfolioClient, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        let assets_limit = config.get_usize(ConfigKey::PricePortfolioAssetsLimit).await?;
        Ok(PortfolioClient::new(self.portfolio_repository(), config, throttle, Arc::new(stream_producer), assets_limit))
    }

    pub fn fetch_balance_changes_consumer(&self, chain: Chain, user_agent: &str) -> FetchBalanceChangesConsumer {
        FetchBalanceChangesConsumer::new(self.chain_providers_for(chain, user_agent), self.portfolio_repository(), self.config())
    }

    fn portfolio_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }
}
