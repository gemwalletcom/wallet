use std::sync::Arc;

use cacher::CacherClient;

use super::ExploreClient;
use crate::Services;

impl Services {
    pub fn explore(&self, cacher: CacherClient) -> ExploreClient {
        ExploreClient::new(Arc::new(cacher.clone()), self.assets_repository(), Arc::new(cacher))
    }
}
