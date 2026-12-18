use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use cacher::CacherClient;
use config_keys::{ConfigKey, ConfigParamKey};
use gem_tracing::info_with_fields;
use prices::{AssetPriceMapping, PriceProvider, PriceProviders};
use primitives::PriceId;
use storage::AssetFilter;
use streamer::consumer::MessageConsumer;

use super::repository::Repository;
use crate::ConfigCacher;

pub struct FetchPricesMetadataConsumerConfig {
    pub retry_interval: Duration,
    pub missing_cooldown: Duration,
    pub metadata_durations: HashMap<PriceProvider, Duration>,
}

impl FetchPricesMetadataConsumerConfig {
    pub async fn read(config: &ConfigCacher) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            retry_interval: config.get_duration(ConfigKey::PriceMetadataRetryInterval).await?,
            missing_cooldown: config.get_duration(ConfigKey::PriceMissingCooldown).await?,
            metadata_durations: config.get_param_durations(PriceProvider::all(), ConfigParamKey::PriceProviderAssetsMetadataDuration).await?,
        })
    }
}

pub struct FetchPricesMetadataConsumer {
    pub(crate) repository: Arc<dyn Repository>,
    pub cooldowns: CacherClient,
    pub providers: PriceProviders,
    pub config: FetchPricesMetadataConsumerConfig,
}

impl MessageConsumer<PriceId, usize> for FetchPricesMetadataConsumer {
    async fn should_consume(&self, price_id: &PriceId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let providers = self.repository.get_price_providers().await?;
        Ok(providers.into_iter().any(|provider| provider.provider == price_id.provider && provider.enabled))
    }

    async fn consume(&self, price_id: PriceId) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let provider = self.providers.get(&price_id.provider).ok_or_else(|| format!("Metadata provider unavailable: {}", price_id.provider))?;
        let id = price_id.to_string();
        self.cooldowns.start_cooldown(&price_id, self.config.retry_interval).await?;
        let mappings: Vec<_> = self
            .repository
            .get_price_asset_ids(id.clone(), vec![AssetFilter::IsEnabled(true)])
            .await?
            .into_iter()
            .map(|asset_id| AssetPriceMapping::new(asset_id, price_id.provider_price_id.clone()))
            .collect();
        if mappings.is_empty() {
            return Ok(0);
        }
        let metadata = provider.get_assets_metadata(mappings).await?;
        let count = metadata.len();
        self.repository.update_assets_metadata(metadata).await?;
        let cooldown = if count == 0 {
            self.config.missing_cooldown
        } else {
            self.config.metadata_durations.get(&price_id.provider).copied().ok_or_else(|| format!("Metadata duration unavailable: {}", price_id.provider))?
        };
        self.cooldowns.start_cooldown(&price_id, cooldown).await?;
        info_with_fields!("update price metadata", price_id = id, count = count);
        Ok(count)
    }
}
