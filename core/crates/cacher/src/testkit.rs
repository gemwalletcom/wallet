use redis::Client;
use redis::aio::{ConnectionManager, ConnectionManagerConfig};

use crate::CacherClient;

const TEST_REDIS_URL: &str = "redis://127.0.0.1:0";

impl CacherClient {
    pub fn mock() -> Self {
        let client = Client::open(TEST_REDIS_URL).unwrap();
        let config = ConnectionManagerConfig::new().set_number_of_retries(0);
        Self {
            connection: ConnectionManager::new_lazy_with_config(client, config).unwrap(),
        }
    }
}
