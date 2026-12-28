use std::error::Error;
use std::sync::Arc;

use config_keys::ConfigKey;
use streamer::StreamProducerQueue;

use super::repository::Repository;
use crate::ConfigCacher;

#[derive(Clone)]
pub struct BalanceChangesPublisher {
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
    stream_producer: Arc<dyn StreamProducerQueue>,
}

impl BalanceChangesPublisher {
    pub(crate) fn new(repository: Arc<dyn Repository>, config: Arc<ConfigCacher>, stream_producer: Arc<dyn StreamProducerQueue>) -> Self {
        Self { repository, config, stream_producer }
    }

    pub async fn publish(&self) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let limit = self.config.get_usize(ConfigKey::BalanceChangesPublishLimit).await?;
        let addresses = self.repository.get_outdated_balance_changes_addresses(limit).await?;
        let count = addresses.len();
        self.stream_producer.publish_fetch_balance_changes(addresses).await?;
        Ok(count)
    }
}
