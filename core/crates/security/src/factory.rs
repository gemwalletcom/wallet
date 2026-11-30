use std::error::Error;
use std::sync::Arc;

use gem_reqwest::ReqwestClient;
use primitives::AccessTokenCacher;

use crate::config::ScanProviderConfig;
use crate::providers::{blockscout::BlockscoutProvider, goplus::GoPlusProvider, hashdit::HashDitProvider, jupiter::JupiterProvider, tronscan::TronscanProvider};
use crate::{TokenScanProviders, TransactionScanProviders};

pub struct ScanProviderFactory;

struct ScanProviders {
    blockscout: Arc<BlockscoutProvider<ReqwestClient>>,
    goplus: Arc<GoPlusProvider<ReqwestClient>>,
    hashdit: Arc<HashDitProvider<ReqwestClient>>,
    jupiter: Arc<JupiterProvider<ReqwestClient>>,
    tronscan: Arc<TronscanProvider<ReqwestClient>>,
}

impl ScanProviders {
    fn new(config: &ScanProviderConfig, access_token_cacher: Arc<dyn AccessTokenCacher>) -> Result<Self, Box<dyn Error + Send + Sync>> {
        let client = gem_reqwest::builder().timeout(config.timeout).build()?;
        let remote = |config: &gem_client::RemoteProviderConfig| ReqwestClient::new(config.url.clone(), client.clone());
        Ok(Self {
            blockscout: Arc::new(BlockscoutProvider::new(remote(&config.blockscout), &config.blockscout.key)),
            goplus: Arc::new(GoPlusProvider::new(
                ReqwestClient::new(config.goplus.url.clone(), client.clone()),
                &config.goplus.public_key,
                &config.goplus.secret_key,
                Some(access_token_cacher),
            )),
            hashdit: Arc::new(HashDitProvider::new(remote(&config.hashdit), &config.hashdit.key)),
            jupiter: Arc::new(JupiterProvider::new(remote(&config.jupiter), &config.jupiter.key)),
            tronscan: Arc::new(TronscanProvider::new(remote(&config.tronscan), &config.tronscan.key)),
        })
    }
}

impl ScanProviderFactory {
    pub fn new_transaction_providers(config: &ScanProviderConfig, access_token_cacher: Arc<dyn AccessTokenCacher>) -> Result<TransactionScanProviders, Box<dyn Error + Send + Sync>> {
        let providers = ScanProviders::new(config, access_token_cacher)?;
        Ok(TransactionScanProviders {
            addresses: vec![providers.goplus, providers.hashdit.clone(), providers.tronscan],
            poisoning: vec![providers.hashdit.clone(), providers.blockscout],
            websites: vec![providers.hashdit],
        })
    }

    pub fn new_token_providers(config: &ScanProviderConfig, access_token_cacher: Arc<dyn AccessTokenCacher>) -> Result<TokenScanProviders, Box<dyn Error + Send + Sync>> {
        let providers = ScanProviders::new(config, access_token_cacher)?;
        Ok(vec![providers.goplus, providers.hashdit, providers.jupiter, providers.tronscan])
    }
}
