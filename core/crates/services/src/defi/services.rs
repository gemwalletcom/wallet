use std::sync::Arc;

use defi::{DefiProviderClient, DefiProviderConfig};

use super::DefiClient;
use super::repository::PostgresRepository;
use crate::Services;

impl Services {
    pub fn defi(&self) -> DefiClient {
        DefiClient::new(Arc::new(PostgresRepository::new(self.database())), DefiProviderClient::new(DefiProviderConfig::from_settings(&self.settings)))
    }
}
