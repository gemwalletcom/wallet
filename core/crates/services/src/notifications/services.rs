use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use chain_providers::ChainProviders;
use config_keys::ConfigKey;
use pusher::{PushProvider, PusherClient, PusherConfig};
use settings::service_user_agent;
use streamer::{ShutdownReceiver, StreamProducer, StreamProducerQueue};

use super::repository::{PostgresRepository, Repository};
use super::{InAppNotificationsConsumer, NotificationsClient, NotificationsConsumer, NotificationsFailedConsumer, PushMetrics, StakeRewardsConfig, StakingRewardsNotifier};
use crate::prices::{PriceAlertClient, PriceAlertMetrics, PriceAlertSender};
use crate::subscriptions::SubscriptionLookup;
use crate::{ConfigCacher, Services};

#[derive(Clone)]
pub struct AlerterJobs {
    repository: Arc<dyn Repository>,
    throttle: CacherClient,
    config: Arc<ConfigCacher>,
    price_alert_client: PriceAlertClient,
    chain_providers: Arc<ChainProviders>,
    stake_rewards_config: StakeRewardsConfig,
    stream_producer: Arc<dyn StreamProducerQueue>,
    subscription_lookup: Arc<SubscriptionLookup>,
    price_alert_metrics: Arc<dyn PriceAlertMetrics>,
}

impl AlerterJobs {
    pub fn price_alert_sender(&self) -> PriceAlertSender {
        PriceAlertSender::new(self.config.clone(), self.price_alert_client.clone(), self.stream_producer.clone(), self.price_alert_metrics.clone())
    }

    pub fn staking_rewards_notifier(&self) -> StakingRewardsNotifier {
        StakingRewardsNotifier::new(
            self.chain_providers.clone(),
            self.repository.clone(),
            self.stake_rewards_config,
            self.throttle.clone(),
            self.stream_producer.clone(),
            self.subscription_lookup.clone(),
        )
    }
}

impl Services {
    pub fn pusher(&self) -> Arc<dyn PushProvider> {
        let config = PusherConfig {
            url: self.settings.pusher.url.clone(),
            topic: self.settings.pusher.ios.topic.clone(),
            enabled: self.settings.pusher.enabled,
        };
        Arc::new(PusherClient::new(config, self.config()))
    }

    pub fn notifications(&self) -> NotificationsClient {
        NotificationsClient::new(self.notifications_repository())
    }

    pub(crate) fn notifications_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }

    pub async fn notifications_consumer(&self, name: &str, shutdown: ShutdownReceiver, metrics: Arc<dyn PushMetrics>) -> Result<NotificationsConsumer, Box<dyn Error + Send + Sync>> {
        Ok(NotificationsConsumer::new(self.pusher(), Arc::new(self.stream_producer(name, shutdown).await?), metrics))
    }

    pub fn notifications_failed_consumer(&self) -> NotificationsFailedConsumer {
        NotificationsFailedConsumer::new(self.notifications_repository())
    }

    pub async fn in_app_notifications_consumer(&self, name: &str, shutdown: ShutdownReceiver) -> Result<InAppNotificationsConsumer, Box<dyn Error + Send + Sync>> {
        Ok(InAppNotificationsConsumer::new(self.notifications_repository(), Arc::new(self.stream_producer(name, shutdown).await?)))
    }

    pub async fn alerter_jobs(&self, stream_producer: StreamProducer, price_alert_metrics: Arc<dyn PriceAlertMetrics>) -> Result<AlerterJobs, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        Ok(AlerterJobs {
            repository: self.notifications_repository(),
            throttle: self.cacher().await?,
            price_alert_client: self.price_alerts(),
            chain_providers: Arc::new(self.chain_providers(&service_user_agent("daemon", Some("stake_rewards")))),
            stake_rewards_config: StakeRewardsConfig {
                threshold: config.get_f64(ConfigKey::AlerterStakeRewardsThreshold).await?,
                lookback: config.get_duration(ConfigKey::AlerterStakeRewardsLookback).await?,
                address_limit: config.get_i64(ConfigKey::AlerterStakeRewardsAddressLimit).await?,
                device_cooldown: config.get_duration(ConfigKey::AlerterStakeRewardsDeviceCooldown).await?,
            },
            config,
            stream_producer: Arc::new(stream_producer),
            subscription_lookup: self.subscription_lookup(),
            price_alert_metrics,
        })
    }
}
