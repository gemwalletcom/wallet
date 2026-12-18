use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use chain_providers::ChainProviders;
use gem_tracing::info_with_fields;
use streamer::{ChainAddressPayload, StreamProducerQueue, consumer::MessageConsumer};

use crate::assets::repository::Repository;

pub struct FetchTokenAddressesConsumer {
    pub provider: ChainProviders,
    pub(crate) repository: Arc<dyn Repository>,
    pub stream_producer: Arc<dyn StreamProducerQueue>,
    pub throttle: CacherClient,
    pub address_max_count: usize,
}

impl FetchTokenAddressesConsumer {
    pub(crate) fn new(provider: ChainProviders, repository: Arc<dyn Repository>, stream_producer: Arc<dyn StreamProducerQueue>, throttle: CacherClient, address_max_count: usize) -> Self {
        Self {
            provider,
            repository,
            stream_producer,
            throttle,
            address_max_count,
        }
    }
}

impl MessageConsumer<ChainAddressPayload, usize> for FetchTokenAddressesConsumer {
    async fn should_consume(&self, payload: &ChainAddressPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.throttle
            .try_start(ThrottledTask::FetchTokenAddresses {
                chain: payload.value.chain.as_ref(),
                address: &payload.value.address,
            })
            .await
    }

    async fn consume(&self, payload: ChainAddressPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let chain_address = payload.value;
        let Some(balances) = self.provider.get_balance_assets(chain_address.chain, chain_address.address.clone()).await? else {
            return Ok(0);
        };
        let over_max_count = balances.len() > self.address_max_count;
        if over_max_count {
            info_with_fields!("address over max count", chain = chain_address.chain.as_ref(), address = chain_address.address.as_str(), tokens = balances.len());
        }
        let update = self.repository.update_token_addresses(chain_address, balances).await?;
        if !over_max_count {
            self.stream_producer.publish_fetch_assets(update.unknown_asset_ids).await?;
        }
        Ok(update.added)
    }
}
