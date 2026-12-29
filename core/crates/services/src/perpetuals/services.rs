use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use chain_providers::ChainProviders;
use config_keys::ConfigKey;
use gem_reqwest::{Service, service_user_agent};
use primitives::Chain;
use streamer::{StreamProducer, StreamProducerQueue};

use super::repository::{PostgresRepository, Repository};
use super::{PerpetualAddressRefresher, PerpetualMetrics, PerpetualPositionClassifier, PerpetualPositionClassifierConfig, PerpetualPositionObserver};
use crate::subscriptions::SubscriptionLookup;
use crate::{ConfigCacher, Services};

#[derive(Clone)]
pub struct PerpetualJobs {
    repository: Arc<dyn Repository>,
    addresses: CacherClient,
    config: Arc<ConfigCacher>,
    providers: Arc<ChainProviders>,
    classifier_config: PerpetualPositionClassifierConfig,
    metrics: Arc<dyn PerpetualMetrics>,
    stream_producer: Arc<dyn StreamProducerQueue>,
    subscription_lookup: Arc<SubscriptionLookup>,
}

impl PerpetualJobs {
    pub fn classifier(&self, chain: Chain) -> PerpetualPositionClassifier {
        PerpetualPositionClassifier::new(chain, self.providers.clone(), self.addresses.clone(), self.classifier_config, self.metrics.clone())
    }

    pub fn observer(&self, chain: Chain) -> PerpetualPositionObserver {
        PerpetualPositionObserver::new(chain, self.providers.clone(), self.addresses.clone(), self.config.clone(), self.stream_producer.clone())
    }

    pub fn address_refresher(&self) -> PerpetualAddressRefresher {
        PerpetualAddressRefresher::new(self.providers.clone(), self.repository.clone(), self.subscription_lookup.clone(), self.addresses.clone())
    }
}

impl Services {
    pub async fn perpetual_jobs(&self, stream_producer: StreamProducer, metrics: Arc<dyn PerpetualMetrics>) -> Result<PerpetualJobs, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        Ok(PerpetualJobs {
            repository: Arc::new(PostgresRepository::new(self.database())),
            addresses: self.cacher().await?,
            providers: Arc::new(self.chain_providers(&service_user_agent(Service::Daemon, Some("perpetual_observer")))),
            classifier_config: PerpetualPositionClassifierConfig {
                trigger_bps: config.get_i64(ConfigKey::PerpetualPriorityTriggerBps).await?,
                liquidation_bps: config.get_i64(ConfigKey::PerpetualPriorityLiquidationBps).await?,
                concurrency: config.get_usize(ConfigKey::PerpetualClassifierConcurrency).await?,
            },
            config,
            metrics,
            stream_producer: Arc::new(stream_producer),
            subscription_lookup: self.subscription_lookup(),
        })
    }
}
