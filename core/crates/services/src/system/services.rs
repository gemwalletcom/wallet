use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use config_keys::ConfigKey;
use streamer::{StreamProducer, StreamProducerQueue};

use super::repository::{PostgresRepository, Repository};
use super::{DeviceUpdater, InactiveDevicesObserver, TransactionCleanup, TransactionCleanupConfig, VersionUpdater};
use crate::Services;
use crate::devices::repository::Repository as DeviceRepository;

#[derive(Clone)]
pub struct SystemJobs {
    repository: Arc<dyn Repository>,
    devices_repository: Arc<dyn DeviceRepository>,
    throttle: CacherClient,
    cleanup_config: TransactionCleanupConfig,
    stream_producer: Arc<dyn StreamProducerQueue>,
}

impl SystemJobs {
    pub fn transaction_cleanup(&self) -> TransactionCleanup {
        TransactionCleanup::new(self.repository.clone(), self.cleanup_config.clone())
    }

    pub fn device_updater(&self) -> DeviceUpdater {
        DeviceUpdater::new(self.repository.clone())
    }

    pub fn inactive_devices_observer(&self) -> InactiveDevicesObserver {
        InactiveDevicesObserver::new(self.repository.clone(), self.devices_repository.clone(), self.throttle.clone(), self.stream_producer.clone())
    }

    pub fn version_updater(&self) -> VersionUpdater {
        VersionUpdater::new(self.repository.clone())
    }
}

impl Services {
    pub async fn system_jobs(&self, stream_producer: StreamProducer) -> Result<SystemJobs, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        Ok(SystemJobs {
            repository: Arc::new(PostgresRepository::new(self.database())),
            devices_repository: self.devices_repository(),
            throttle: self.cacher().await?,
            cleanup_config: TransactionCleanupConfig {
                address_max_count: config.get_i64(ConfigKey::TransactionCleanupAddressMaxCount).await?,
                address_limit: config.get_usize(ConfigKey::TransactionCleanupAddressLimit).await?,
                lookback: config.get_duration(ConfigKey::TransactionCleanupLookback).await?,
            },
            stream_producer: Arc::new(stream_producer),
        })
    }
}
