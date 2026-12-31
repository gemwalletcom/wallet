use std::error::Error;

use cacher::CacherClient;

use super::ExploreClient;
use crate::Services;

impl Services {
    pub async fn explore(&self, cacher: CacherClient) -> Result<ExploreClient, Box<dyn Error + Send + Sync>> {
        Ok(ExploreClient::new(self.markets(cacher.clone()), self.assets(), self.prices(cacher.clone()), self.search(cacher).await?))
    }
}
