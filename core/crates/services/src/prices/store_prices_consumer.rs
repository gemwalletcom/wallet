use crate::prices::PriceClient;
use std::error::Error;
use std::time::Duration;

use streamer::{PricesPayload, consumer::MessageConsumer};

pub struct StorePricesConsumer {
    pub price_client: PriceClient,
    pub primary_price_max_age: Duration,
    pub outdated: Duration,
}

impl StorePricesConsumer {
    pub(crate) fn new(price_client: PriceClient, primary_price_max_age: Duration, outdated: Duration) -> Self {
        Self {
            price_client,
            primary_price_max_age,
            outdated,
        }
    }
}

impl MessageConsumer<PricesPayload, usize> for StorePricesConsumer {
    async fn should_consume(&self, _payload: &PricesPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(true)
    }

    async fn consume(&self, payload: PricesPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let prices = payload.prices;
        let cache_entries = self.price_client.store_prices(prices, self.primary_price_max_age).await?;
        let count = cache_entries.len();
        if count == 0 {
            return Ok(0);
        }
        self.price_client.set_cache_prices(cache_entries, self.outdated).await?;

        Ok(count)
    }
}
