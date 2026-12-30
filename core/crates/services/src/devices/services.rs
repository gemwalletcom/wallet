use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use config_keys::ConfigKey;
use streamer::StreamProducer;

use super::repository::{PostgresRepository, Repository};
use super::{AddressStatusClient, DeviceStreamClient, DevicesClient, WalletConfigurationClient, WalletsClient};
use crate::Services;

impl Services {
    pub fn devices(&self) -> DevicesClient {
        DevicesClient::new(self.devices_repository(), self.pusher())
    }

    pub async fn wallets(&self, stream_producer: StreamProducer) -> Result<WalletsClient, Box<dyn Error + Send + Sync>> {
        let subscriptions_limit = self.config().get_usize(ConfigKey::DeviceSubscriptionsLimit).await?;
        Ok(WalletsClient::new(self.devices_repository(), Arc::new(stream_producer), subscriptions_limit))
    }

    pub fn wallet_configuration(&self, cacher: CacherClient, stream_producer: StreamProducer, user_agent: &str) -> WalletConfigurationClient {
        WalletConfigurationClient::new(self.devices_repository(), self.address_statuses(cacher, stream_producer, user_agent))
    }

    pub(crate) fn address_statuses(&self, cacher: CacherClient, stream_producer: StreamProducer, user_agent: &str) -> AddressStatusClient {
        AddressStatusClient::new(self.chain_providers(user_agent), Arc::new(cacher), self.subscription_lookup(), Arc::new(stream_producer))
    }

    pub async fn device_stream(&self, cacher: CacherClient) -> Result<DeviceStreamClient, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        Ok(DeviceStreamClient::new(
            cacher,
            config.get_duration(ConfigKey::DeviceStreamRetention).await?,
            config.get_usize(ConfigKey::DeviceStreamHistoryLimit).await?,
        ))
    }

    pub(crate) fn devices_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }
}
