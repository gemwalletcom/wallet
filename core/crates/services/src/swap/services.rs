use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use chain_providers::ProviderFactory;
use gem_reqwest::NativeProvider;
use swapper::swapper::GemSwapper;

use super::{BridgersProxyClient, ChainflipProxyClient, NearIntentsProxyClient, RelayProxyClient, SwapClient, SwapsXyzProxyClient};
use crate::Services;

impl Services {
    pub fn swapper(&self) -> Arc<GemSwapper> {
        Arc::new(GemSwapper::new(Arc::new(NativeProvider::new_with_endpoints(ProviderFactory::get_chain_endpoints(&self.settings)))))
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
