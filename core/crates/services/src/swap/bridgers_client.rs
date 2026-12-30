use std::error::Error;

use cacher::CacherClient;
use primitives::SwapProvider;
use swapper::bridgers::SwapRequest;

use super::proxy_client::SwapProxyClient;

pub struct BridgersProxyClient {
    client: SwapProxyClient,
}

impl BridgersProxyClient {
    pub fn new(url: String, deposit_addresses: CacherClient) -> Self {
        Self {
            client: SwapProxyClient::new(url, deposit_addresses, SwapProvider::Bridgers),
        }
    }

    pub async fn swap(&self, request: &SwapRequest) -> Result<gem_client::Response, Box<dyn Error + Send + Sync>> {
        Ok(self.client.post("/api/sswap/swap", request).await?)
    }
}
