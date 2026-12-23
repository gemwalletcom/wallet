use cacher::CacherClient;

use super::ExploreClient;
use crate::Services;

impl Services {
    pub fn explore(&self, cacher: CacherClient) -> ExploreClient {
        ExploreClient::new(self.markets(cacher.clone()), self.assets(), self.prices(cacher))
    }
}
