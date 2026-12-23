use std::error::Error;
use std::time::Duration;

use config_keys::ConfigKey;

use crate::config::ConfigCacher;

pub struct StoreTransactionsSwapsConsumerConfig {
    pub max_output_to_input_value: f64,
    pub max_input_to_output_value: f64,
    pub primary_price_max_age: Duration,
}

impl StoreTransactionsSwapsConsumerConfig {
    pub async fn read(config: &ConfigCacher) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            max_output_to_input_value: config.get_f64(ConfigKey::TransactionsSwapMaxOutputToInputValue).await?,
            max_input_to_output_value: config.get_f64(ConfigKey::TransactionsSwapMaxInputToOutputValue).await?,
            primary_price_max_age: config.get_duration(ConfigKey::PricePrimaryMaxAge).await?,
        })
    }
}
