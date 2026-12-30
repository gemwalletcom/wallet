use std::error::Error;

use cacher::CacherClient;
use primitives::SwapProvider;
use swapper::near_intents::QuoteRequest;

use super::proxy_client::SwapProxyClient;

pub struct NearIntentsProxyClient {
    client: SwapProxyClient,
}

impl NearIntentsProxyClient {
    pub fn new(url: String, deposit_addresses: CacherClient) -> Self {
        Self {
            client: SwapProxyClient::new(url, deposit_addresses, SwapProvider::NearIntents),
        }
    }

    pub async fn quote(&self, request: &QuoteRequest) -> Result<gem_client::Response, Box<dyn Error + Send + Sync>> {
        Ok(self.client.post("/v0/quote", request).await?)
    }
}
