use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use chain_providers::ChainProviders;
use config_keys::ConfigKey;
use gem_tracing::info_with_fields;
use streamer::{ChainAddressPayload, StreamProducerQueue, consumer::MessageConsumer};

use crate::ConfigCacher;
use crate::assets::AssetMetrics;
use crate::assets::repository::Repository;

pub struct FetchTokenAddressesConsumerConfig {
    pub address_max_count: usize,
}

impl FetchTokenAddressesConsumerConfig {
    pub async fn read(config: &ConfigCacher) -> Result<Self, Box<dyn Error + Send + Sync>> {
        Ok(Self {
            address_max_count: config.get_usize(ConfigKey::AssetsFetchAddressMaxCount).await?,
        })
    }
}

pub struct FetchTokenAddressesConsumer {
    pub provider: ChainProviders,
    pub(crate) repository: Arc<dyn Repository>,
    pub stream_producer: Arc<dyn StreamProducerQueue>,
    pub throttle: CacherClient,
    pub config: FetchTokenAddressesConsumerConfig,
    pub metrics: Arc<dyn AssetMetrics>,
}

impl FetchTokenAddressesConsumer {
    pub(crate) fn new(provider: ChainProviders, repository: Arc<dyn Repository>, stream_producer: Arc<dyn StreamProducerQueue>, throttle: CacherClient, config: FetchTokenAddressesConsumerConfig, metrics: Arc<dyn AssetMetrics>) -> Self {
        Self {
            provider,
            repository,
            stream_producer,
            throttle,
            config,
            metrics,
        }
    }
}

impl MessageConsumer<ChainAddressPayload, usize> for FetchTokenAddressesConsumer {
    async fn should_consume(&self, payload: &ChainAddressPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.throttle
            .try_start(ThrottledTask::FetchTokenAddresses {
                chain: payload.value.chain.as_ref(),
                address: &payload.value.address,
            })
            .await
    }

    async fn consume(&self, payload: ChainAddressPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let chain_address = payload.value;
        let chain = chain_address.chain;
        let Some(balances) = self.provider.get_balance_assets(chain, chain_address.address.clone()).await? else {
            return Ok(0);
        };
        let over_max_count = balances.len() > self.config.address_max_count;
        if over_max_count {
            info_with_fields!("address over max count", chain = chain.as_ref(), address = chain_address.address.as_str(), tokens = balances.len());
        }
        let update = self.repository.update_token_addresses(chain_address, balances).await?;
        if over_max_count {
            self.metrics.record_skipped(chain, update.unknown_asset_ids.len());
        } else {
            self.stream_producer.publish_fetch_assets(update.unknown_asset_ids).await?;
        }
        Ok(update.added)
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Asset, AssetBalance, AssetId, Chain, ChainAddress};
    use streamer::QueueName;

    use super::*;
    use crate::testkit::{MemoryAssetRepository, RecordingAssetMetrics, RecordingStreamProducer, StaticChainProvider};

    #[tokio::test]
    async fn test_consume() {
        let known = Asset::mock_ethereum_usdc();
        let unknown = AssetId::from_token(Chain::Ethereum, "0xunknown");
        let balances = vec![AssetBalance::new(known.id.clone(), 1u32.into()), AssetBalance::new(unknown.clone(), 1u32.into())];
        let queued = vec![(QueueName::FetchAssets, serde_json::to_value(vec![unknown]).unwrap())];

        for (address_max_count, published, skipped) in [(2, queued, vec![]), (1, vec![], vec![(Chain::Ethereum, 1)])] {
            let producer = Arc::new(RecordingStreamProducer::new());
            let metrics = Arc::new(RecordingAssetMetrics::default());
            let consumer = FetchTokenAddressesConsumer::new(
                ChainProviders::mock(StaticChainProvider {
                    chain: Chain::Ethereum,
                    tokens: vec![],
                    balances: balances.clone(),
                }),
                Arc::new(MemoryAssetRepository::new(vec![known.as_basic_primitive()])),
                producer.clone(),
                CacherClient::mock(),
                FetchTokenAddressesConsumerConfig { address_max_count },
                metrics.clone(),
            );

            assert_eq!(consumer.consume(ChainAddressPayload::new(ChainAddress::new(Chain::Ethereum, "0xaddress".to_string()))).await.unwrap(), 1);
            assert_eq!(producer.published(), published);
            assert_eq!(metrics.skipped(), skipped);
        }
    }
}
