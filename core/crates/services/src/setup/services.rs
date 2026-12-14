use std::sync::Arc;

use super::repository::{PostgresRepository, Repository};
use crate::Services;

impl Services {
    pub(crate) fn setup_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }
}
