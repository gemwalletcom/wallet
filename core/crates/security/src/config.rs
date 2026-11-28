use std::time::Duration;

use gem_client::RemoteProviderConfig;
use settings::Settings;

pub struct ScanProviderRemoteConfig {
    pub url: String,
    pub public_key: String,
    pub secret_key: String,
}

pub struct ScanProviderConfig {
    pub timeout: Duration,
    pub blockscout: RemoteProviderConfig,
    pub goplus: ScanProviderRemoteConfig,
    pub hashdit: RemoteProviderConfig,
    pub jupiter: RemoteProviderConfig,
    pub tronscan: RemoteProviderConfig,
}

impl ScanProviderConfig {
    pub fn new(settings: &Settings, timeout: Duration) -> Self {
        let security = &settings.security;
        Self {
            timeout,
            blockscout: settings.indexer.blockscout.remote_provider_config(),
            goplus: ScanProviderRemoteConfig {
                url: security.goplus.url.clone(),
                public_key: security.goplus.key.public.clone(),
                secret_key: security.goplus.key.secret.clone(),
            },
            hashdit: security.hashdit.remote_provider_config(),
            jupiter: security.jupiter.remote_provider_config(),
            tronscan: security.tronscan.remote_provider_config(),
        }
    }
}
