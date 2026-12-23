use std::error::Error;
use std::sync::Arc;

use cacher::{AccessTokenCacherClient, CacherClient};
use config_keys::ConfigKey;
use gem_reqwest::ReqwestClient;
use security::providers::goplus::GoPlusProvider;
use security::{ScanProviderConfig, ScanProviderFactory, TokenScanProviders, TransactionScanProviders};

use super::repository::PostgresRepository;
use super::{ScanClient, ScanMetrics, scan_providers};
use crate::Services;

impl Services {
    pub async fn scan_providers(&self, cacher: CacherClient) -> Result<TransactionScanProviders, Box<dyn Error + Send + Sync>> {
        let config = self.config();
        scan_providers(&self.settings, cacher, config.get_duration(ConfigKey::ScanTimeout).await?, config.get_duration(ConfigKey::AccessTokenExpirationMargin).await?)
    }

    pub fn scan(&self, providers: TransactionScanProviders, cacher: CacherClient, metrics: Arc<dyn ScanMetrics>) -> ScanClient {
        ScanClient::new(Arc::new(PostgresRepository::new(self.database())), self.config(), cacher, providers, metrics)
    }

    pub(crate) async fn token_scan_providers(&self) -> Result<TokenScanProviders, Box<dyn Error + Send + Sync>> {
        let config = ScanProviderConfig::new(&self.settings, self.config().get_duration(ConfigKey::ScanTokenTimeout).await?);
        let expiration_margin = self.config().get_duration(ConfigKey::AccessTokenExpirationMargin).await?;
        let access_tokens = Arc::new(AccessTokenCacherClient::new(self.cacher().await?, GoPlusProvider::<ReqwestClient>::NAME, expiration_margin));
        ScanProviderFactory::new_token_providers(&config, access_tokens)
    }
}
