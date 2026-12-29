use std::sync::Arc;

use cacher::CacherClient;

use super::repository::PostgresRepository;
use super::{ChainClient, FeeEstimatesClient, NodesStatusClient};
use crate::Services;
use crate::assets::AssetsClient;
use crate::prices::PriceClient;

impl Services {
    pub fn chain(&self, user_agent: &str) -> ChainClient {
        ChainClient::new(self.chain_providers(user_agent))
    }

    pub fn fee_estimates(&self, assets: AssetsClient, prices: PriceClient, cacher: CacherClient, user_agent: &str) -> FeeEstimatesClient {
        FeeEstimatesClient::new(self.chain(user_agent), assets, prices, Arc::new(PostgresRepository::new(self.database())), Arc::new(cacher))
    }

    pub fn nodes_status(&self, user_agent: &str) -> Result<NodesStatusClient, reqwest::Error> {
        NodesStatusClient::new(user_agent)
    }
}
