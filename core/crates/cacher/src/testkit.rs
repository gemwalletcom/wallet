use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use config_keys::CacheRetentionKey;
use primitives::parse_duration;
use redis::Client;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};

use crate::{CacheRetentionConfig, CacherClient};

const TEST_REDIS_URL: &str = "redis://127.0.0.1:0";

pub struct DefaultCacheRetentionConfig;

#[async_trait]
impl CacheRetentionConfig for DefaultCacheRetentionConfig {
    async fn cache_retention(&self, key: CacheRetentionKey) -> Result<Duration, Box<dyn Error + Send + Sync>> {
        Ok(parse_duration(key.default_value()).unwrap())
    }
}

impl CacherClient {
    pub fn mock() -> Self {
        let client = Client::open(TEST_REDIS_URL).unwrap();
        let config = ConnectionManagerConfig::new().set_number_of_retries(0);
        Self {
            connection: ConnectionManager::new_lazy_with_config(client, config).unwrap(),
            config: Arc::new(DefaultCacheRetentionConfig),
        }
    }
}
