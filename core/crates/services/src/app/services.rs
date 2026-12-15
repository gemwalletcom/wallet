use std::error::Error;
use std::sync::Arc;

use fiat::{FiatProviderFactory, IpAddressProvider};

use super::repository::PostgresRepository;
use super::{CachedIpAddressProvider, ConfigClient};
use crate::Services;

impl Services {
    pub async fn app_config(&self) -> Result<ConfigClient, Box<dyn Error + Send + Sync>> {
        Ok(ConfigClient::new(Arc::new(PostgresRepository::new(self.database())), self.ip_address_provider().await?, self.asset_catalog().await?))
    }

    pub(crate) async fn ip_address_provider(&self) -> Result<Arc<dyn IpAddressProvider>, Box<dyn Error + Send + Sync>> {
        let provider = Arc::new(FiatProviderFactory::new_ip_check_client(&self.settings));
        Ok(Arc::new(CachedIpAddressProvider::new(self.cacher().await?, provider)))
    }
}
