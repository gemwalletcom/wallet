use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use chain_providers::ChainProviders;
use gem_tracing::info_with_fields;
use streamer::{FetchAssetsPayload, StreamProducerQueue, consumer::MessageConsumer};

use crate::assets::repository::Repository;
use crate::assets::{AssetClassificationRules, AssetMetrics};

pub struct FetchAssetsConsumer {
    pub(crate) repository: Arc<dyn Repository>,
    pub providers: ChainProviders,
    pub throttle: CacherClient,
    pub classification_rules: AssetClassificationRules,
    pub stream_producer: Arc<dyn StreamProducerQueue>,
    pub metrics: Arc<dyn AssetMetrics>,
}

impl MessageConsumer<FetchAssetsPayload, usize> for FetchAssetsConsumer {
    async fn should_consume(&self, payload: &FetchAssetsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.throttle.try_start(ThrottledTask::FetchAssets { asset_id: &payload.asset_id.to_string() }).await
    }

    async fn consume(&self, payload: FetchAssetsPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        if payload.asset_id.is_native() {
            return Ok(0);
        }
        let token_id = payload.asset_id.get_token_id()?.clone();
        let asset = self.providers.get_token_data(payload.asset_id.chain, token_id.clone()).await?;
        let classified = self.classification_rules.classified(asset.as_basic_primitive());
        let added = self.repository.add_assets(vec![classified]).await?;
        if added > 0 {
            self.stream_producer.publish_fetch_asset_status(payload.asset_id.clone()).await?;
            self.metrics.record_added(payload.asset_id.chain, added);
        }
        let name = format!("{:?}", asset.name);
        info_with_fields!("fetch asset", chain = payload.asset_id.chain.as_ref(), symbol = asset.symbol.as_str(), name = name.as_str(), added = added);
        Ok(added)
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Asset, Chain};

    use super::*;
    use crate::testkit::{MemoryAssetRepository, RecordingAssetMetrics, RecordingStreamProducer, StaticChainProvider};

    #[tokio::test]
    async fn test_consume() {
        let asset = Asset::mock_ethereum_usdc();

        for (candidates, added, recorded) in [(vec![], 1, vec![(Chain::Ethereum, 1)]), (vec![asset.as_basic_primitive()], 0, vec![])] {
            let metrics = Arc::new(RecordingAssetMetrics::default());
            let consumer = FetchAssetsConsumer {
                repository: Arc::new(MemoryAssetRepository::new(candidates)),
                providers: ChainProviders::mock(StaticChainProvider {
                    chain: Chain::Ethereum,
                    tokens: vec![asset.clone()],
                    balances: vec![],
                }),
                throttle: CacherClient::mock(),
                classification_rules: AssetClassificationRules::mock_with_spam_marker("www."),
                stream_producer: Arc::new(RecordingStreamProducer::new()),
                metrics: metrics.clone(),
            };

            assert_eq!(consumer.consume(FetchAssetsPayload { asset_id: asset.id.clone() }).await.unwrap(), added);
            assert_eq!(metrics.added(), recorded);
        }
    }
}
