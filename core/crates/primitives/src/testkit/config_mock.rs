use crate::{ConfigResponse, ConfigVersions, Features, SwapConfig};

impl ConfigResponse {
    pub fn mock() -> Self {
        ConfigResponse {
            releases: vec![],
            versions: ConfigVersions {
                fiat_on_ramp_assets: 0,
                fiat_off_ramp_assets: 0,
                swap_assets: 0,
            },
            swap: SwapConfig { enabled_providers: vec![] },
            features: Features {
                buy: true,
                sell: true,
                swap: true,
                perpetuals: true,
                rewards: true,
                staking: true,
            },
            country: "GB".to_string(),
        }
    }
}
