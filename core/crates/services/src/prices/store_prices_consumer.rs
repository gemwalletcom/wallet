use crate::ConfigCacher;
use crate::prices::PriceClient;
use std::error::Error;
use std::time::Duration;

use config_keys::ConfigKey;
use streamer::{PricesPayload, consumer::MessageConsumer};

pub struct StorePricesConsumerConfig {
    pub primary_price_max_age: Duration,
    pub outdated: Duration,
}

impl StorePricesConsumerConfig {
    pub async fn read(config: &ConfigCacher) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            primary_price_max_age: config.get_duration(ConfigKey::PricePrimaryMaxAge).await?,
            outdated: config.get_duration(ConfigKey::PriceOutdated).await?,
        })
    }
}

pub struct StorePricesConsumer {
    pub price_client: PriceClient,
    pub config: StorePricesConsumerConfig,
}

impl StorePricesConsumer {
    pub(crate) fn new(price_client: PriceClient, config: StorePricesConsumerConfig) -> Self {
        Self { price_client, config }
    }
}

impl MessageConsumer<PricesPayload, usize> for StorePricesConsumer {
    async fn should_consume(&self, _payload: &PricesPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(true)
    }

    async fn consume(&self, payload: PricesPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let prices = payload.prices;
        let cache_entries = self.price_client.store_prices(prices, self.config.primary_price_max_age).await?;
        let count = cache_entries.len();
        if count == 0 {
            return Ok(0);
        }
        self.price_client.set_cache_prices(cache_entries, self.config.outdated).await?;

        Ok(count)
    }
}
