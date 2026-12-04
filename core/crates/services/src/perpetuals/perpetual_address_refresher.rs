use std::error::Error;
use std::sync::Arc;

use chain_providers::ChainProviders;
use gem_tracing::info_with_fields;
use primitives::Chain;

use super::repository::Repository;

pub struct PerpetualAddressRefresher {
    providers: Arc<ChainProviders>,
    repository: Arc<dyn Repository>,
}

impl PerpetualAddressRefresher {
    pub(crate) fn new(providers: Arc<ChainProviders>, repository: Arc<dyn Repository>) -> Self {
        Self { providers, repository }
    }

    pub async fn update(&self, chain: Chain) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let addresses = self.providers.get_perpetual_addresses(chain).await?;
        let count = self.repository.set_perpetual_addresses(addresses).await?;

        info_with_fields!("perpetual_refresher", chain = chain.as_ref(), addresses = count);

        Ok(count)
    }
}
