use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use chain_providers::ChainProviders;
use coingecko::CoinGeckoClient;
use config_keys::ConfigKey;
use lists::CoinGeckoListProvider;
use prices::PriceProvider;
use primitives::Chain;
use streamer::StreamProducer;

use super::repository::{PostgresRepository, Repository};
use super::{
    AssetClassificationRules, AssetMetrics, AssetRankUpdater, AssetsClient, AssetsHasPriceUpdater, AssetsImagesUpdater, FetchAssetAssociationsConsumer, FetchAssetStatusConsumer, FetchAssetsConsumer, FetchCoinAddressesConsumer,
    FetchListConsumer, FetchTokenAddressesConsumer, FetchTokenAddressesConsumerConfig, ListsClient, PerpetualUpdater, SearchClient, StakeApyUpdater, UsageRankUpdater, UsageRankUpdaterConfig, ValidatorScanner,
};
use crate::{Services, StaticAssetsClient};

#[derive(Clone)]
pub struct AssetsJobs {
    repository: Arc<dyn Repository>,
    classification_rules: AssetClassificationRules,
    usage_rank_config: UsageRankUpdaterConfig,
    static_assets_client: StaticAssetsClient,
}

impl AssetsJobs {
    pub fn asset_rank_updater(&self) -> AssetRankUpdater {
        AssetRankUpdater::new(self.repository.clone(), self.classification_rules.clone())
    }

    pub fn perpetual_updater(&self, providers: Arc<ChainProviders>) -> PerpetualUpdater {
        PerpetualUpdater::new(providers, self.repository.clone())
    }

    pub fn usage_rank_updater(&self) -> UsageRankUpdater {
        UsageRankUpdater::new(self.repository.clone(), self.usage_rank_config)
    }

    pub fn assets_images_updater(&self) -> AssetsImagesUpdater {
        AssetsImagesUpdater::new(self.static_assets_client.clone(), self.repository.clone())
    }

    pub fn assets_has_price_updater(&self) -> AssetsHasPriceUpdater {
        AssetsHasPriceUpdater::new(self.repository.clone())
    }

    pub fn stake_apy_updater(&self, providers: Arc<ChainProviders>) -> StakeApyUpdater {
        StakeApyUpdater::new(providers, self.repository.clone())
    }

    pub fn validator_scanner(&self, providers: Arc<ChainProviders>) -> ValidatorScanner {
        ValidatorScanner::new(providers, self.static_assets_client.clone(), self.repository.clone())
    }
}

impl Services {
    pub fn lists(&self) -> ListsClient {
        let coingecko = CoinGeckoClient::new(self.settings.coingecko.remote_provider_config());
        ListsClient::new(self.assets_repository(), vec![Arc::new(CoinGeckoListProvider::new(coingecko))])
    }

    pub fn assets(&self) -> AssetsClient {
        AssetsClient::new(self.assets_repository(), self.config())
    }

    pub async fn search(&self, cacher: CacherClient) -> Result<SearchClient, Box<dyn Error + Send + Sync>> {
        Ok(SearchClient::new(self.config(), Arc::new(self.search_index().await?), Arc::new(cacher)))
    }

    pub(crate) fn assets_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }

    pub fn fetch_asset_associations_consumer(&self) -> FetchAssetAssociationsConsumer {
        FetchAssetAssociationsConsumer {
            repository: self.assets_repository(),
            providers: self.price_providers(PriceProvider::all()),
        }
    }

    pub async fn fetch_assets_consumer(&self, user_agent: &str, stream_producer: StreamProducer, metrics: Arc<dyn AssetMetrics>) -> Result<FetchAssetsConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchAssetsConsumer {
            repository: self.assets_repository(),
            providers: self.chain_providers(user_agent),
            throttle: self.cacher().await?,
            classification_rules: AssetClassificationRules::from_config(&self.config()).await?,
            stream_producer: Arc::new(stream_producer),
            metrics,
        })
    }

    pub async fn fetch_asset_status_consumer(&self, metrics: Arc<dyn AssetMetrics>) -> Result<FetchAssetStatusConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchAssetStatusConsumer {
            repository: self.assets_repository(),
            providers: self.token_scan_providers().await?,
            metrics,
        })
    }

    pub fn fetch_list_consumer(&self) -> FetchListConsumer {
        FetchListConsumer { lists_client: self.lists() }
    }

    pub async fn fetch_token_addresses_consumer(&self, chain: Chain, user_agent: &str, stream_producer: StreamProducer, metrics: Arc<dyn AssetMetrics>) -> Result<FetchTokenAddressesConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchTokenAddressesConsumer::new(
            self.chain_providers_for(chain, user_agent),
            self.assets_repository(),
            Arc::new(stream_producer),
            self.cacher().await?,
            FetchTokenAddressesConsumerConfig::read(&self.config()).await?,
            metrics,
        ))
    }

    pub async fn fetch_coin_addresses_consumer(&self, chain: Chain, user_agent: &str) -> Result<FetchCoinAddressesConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchCoinAddressesConsumer::new(self.chain_providers_for(chain, user_agent), self.assets_repository(), self.cacher().await?))
    }

    pub async fn assets_jobs(&self) -> Result<AssetsJobs, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        Ok(AssetsJobs {
            repository: self.assets_repository(),
            classification_rules: AssetClassificationRules::from_config(&config).await?,
            usage_rank_config: UsageRankUpdaterConfig {
                batch_size: config.get_usize(ConfigKey::AssetsUsageRankBatchSize).await?,
                retention: config.get_duration(ConfigKey::AssetsUsageRankRetention).await?,
            },
            static_assets_client: StaticAssetsClient::new(&self.settings.assets.url),
        })
    }
}
