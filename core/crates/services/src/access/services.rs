use std::sync::Arc;

use super::AccessClient;
use super::repository::PostgresRepository;
use crate::Services;

impl Services {
    pub fn access(&self) -> AccessClient {
        AccessClient::new(Arc::new(PostgresRepository::new(self.database())))
    }
}
