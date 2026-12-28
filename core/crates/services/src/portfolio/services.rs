use std::sync::Arc;

use cacher::CacherClient;
use primitives::Chain;
use streamer::StreamProducer;

use super::repository::{PostgresRepository, Repository};
use super::{BalanceChangesPublisher, FetchBalanceChangesConsumer, PortfolioClient};
use crate::Services;

impl Services {
    pub fn portfolio(&self, throttle: CacherClient, stream_producer: StreamProducer) -> PortfolioClient {
        PortfolioClient::new(self.portfolio_repository(), self.config(), throttle, Arc::new(stream_producer))
    }

    pub fn balance_changes_publisher(&self, stream_producer: StreamProducer) -> BalanceChangesPublisher {
        BalanceChangesPublisher::new(self.portfolio_repository(), self.config(), Arc::new(stream_producer))
    }

    pub fn fetch_balance_changes_consumer(&self, chain: Chain, user_agent: &str) -> FetchBalanceChangesConsumer {
        FetchBalanceChangesConsumer::new(self.chain_providers_for(chain, user_agent), self.portfolio_repository(), self.config())
    }

    fn portfolio_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }
}
