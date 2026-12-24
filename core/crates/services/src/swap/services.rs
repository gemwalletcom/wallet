use std::error::Error;
use std::sync::Arc;

use async_trait::async_trait;
use cacher::CacherClient;
use chain_providers::ProviderFactory;
use gem_jsonrpc::{
    RpcResponse, Target,
    alien::{AlienError, RpcProvider},
};
use gem_reqwest::NativeProvider;
use primitives::Chain;
use swapper::{config::get_swap_proxy_url, swapper::GemSwapper};

use super::{BridgersProxyClient, ChainflipProxyClient, NearIntentsProxyClient, RelayProxyClient, SwapClient, SwapsXyzProxyClient};
use crate::Services;

#[derive(Debug)]
struct SwapRpcProvider {
    provider: NativeProvider,
    url: String,
}

impl SwapRpcProvider {
    fn target_url(&self, url: String) -> String {
        match url.strip_prefix(&get_swap_proxy_url("")) {
            Some(path) => format!("{}/{path}", self.url),
            None => url,
        }
    }
}

#[async_trait]
impl gem_jsonrpc::RpcProvider for SwapRpcProvider {
    type Error = AlienError;

    async fn request(&self, target: Target) -> Result<RpcResponse, AlienError> {
        let url = self.target_url(target.url);
        self.provider.request(Target { url, ..target }).await
    }
}

impl RpcProvider for SwapRpcProvider {
    fn get_endpoint(&self, chain: Chain) -> Result<String, AlienError> {
        self.provider.get_endpoint(chain)
    }
}

impl Services {
    pub fn swapper(&self) -> Arc<GemSwapper> {
        Arc::new(GemSwapper::new(Arc::new(SwapRpcProvider {
            provider: NativeProvider::new_with_endpoints(ProviderFactory::get_chain_endpoints(&self.settings)),
            url: self.settings.swap.url.clone(),
        })))
    }

    pub async fn swap(&self) -> Result<SwapClient, Box<dyn Error + Send + Sync>> {
        Ok(SwapClient::new(self.asset_catalog().await?))
    }

    pub fn near_intents(&self, deposit_addresses: CacherClient) -> NearIntentsProxyClient {
        NearIntentsProxyClient::new(self.settings.swap.nearintents.url.clone(), deposit_addresses)
    }

    pub fn swaps_xyz(&self, deposit_addresses: CacherClient) -> SwapsXyzProxyClient {
        SwapsXyzProxyClient::new(self.settings.swap.swapsxyz.url.clone(), deposit_addresses)
    }

    pub fn relay(&self, deposit_addresses: CacherClient) -> RelayProxyClient {
        RelayProxyClient::new(self.settings.swap.relay.url.clone(), deposit_addresses)
    }

    pub fn bridgers(&self, deposit_addresses: CacherClient) -> BridgersProxyClient {
        BridgersProxyClient::new(self.settings.swap.bridgers.url.clone(), deposit_addresses)
    }

    pub fn chainflip(&self, deposit_addresses: CacherClient) -> ChainflipProxyClient {
        ChainflipProxyClient::new(self.settings.swap.chainflip.url.clone(), deposit_addresses)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_target_url() {
        let provider = SwapRpcProvider {
            provider: NativeProvider::default(),
            url: "http://localhost/swap".to_string(),
        };

        assert_eq!(provider.target_url(get_swap_proxy_url("near-intents/1click/v0/status")), "http://localhost/swap/near-intents/1click/v0/status");
        assert_eq!(provider.target_url("https://ethereum.example.com/".to_string()), "https://ethereum.example.com/");
    }
}
