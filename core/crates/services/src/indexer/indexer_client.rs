use std::error::Error;
use std::sync::Arc;

use cacher::{CacherClient, ThrottledTask};
use primitives::{AssetId, BalanceHistorySource, ChainAddress, NFTAssetId, TransactionIdRequest};
use streamer::{ChainAddressPayload, FetchAssetAssociationsPayload, FetchListPayload, FetchPricesPayload, FetchTransactionsPayload, StreamProducerQueue};

use crate::assets::repository::Repository;
use crate::portfolio::source_addresses;

pub struct IndexerClient {
    assets: Arc<dyn Repository>,
    throttle: CacherClient,
    stream_producer: Arc<dyn StreamProducerQueue>,
}

impl IndexerClient {
    pub(crate) fn new(assets: Arc<dyn Repository>, throttle: CacherClient, stream_producer: Arc<dyn StreamProducerQueue>) -> Self {
        Self { assets, throttle, stream_producer }
    }

    pub async fn refresh_addresses(&self, addresses: &[ChainAddress]) -> Result<(), Box<dyn Error + Send + Sync>> {
        let fetches = addresses.iter().flat_map(address_fetches).collect::<Vec<_>>();
        self.throttle.reset(&fetches).await?;
        self.stream_producer.publish_new_addresses(addresses.iter().cloned().map(ChainAddressPayload::from).collect()).await?;
        self.stream_producer.publish_fetch_balance_changes(source_addresses(addresses, BalanceHistorySource::Endpoint)).await?;
        Ok(())
    }

    pub async fn refresh_asset(&self, asset_id: AssetId) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.throttle.reset(&[ThrottledTask::FetchAssets { asset_id: &asset_id.to_string() }]).await?;
        self.stream_producer.publish_fetch_assets(vec![asset_id]).await?;
        Ok(())
    }

    pub async fn fetch_asset_associations(&self, payload: FetchAssetAssociationsPayload) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.stream_producer.publish_fetch_asset_associations(payload).await?;
        Ok(())
    }

    pub async fn fetch_asset_status(&self, asset_id: AssetId) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.assets.get_asset(asset_id.clone()).await?;
        self.stream_producer.publish_fetch_asset_status(asset_id).await?;
        Ok(())
    }

    pub async fn fetch_list(&self, payload: FetchListPayload) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.stream_producer.publish_fetch_list(payload).await?;
        Ok(())
    }

    pub async fn fetch_prices(&self, payload: FetchPricesPayload) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.stream_producer.publish_fetch_prices(payload).await?;
        Ok(())
    }

    pub async fn fetch_nft_asset(&self, asset_id: NFTAssetId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.stream_producer.publish_fetch_nft_asset(asset_id).await
    }

    pub async fn refresh_nft_asset(&self, asset_id: NFTAssetId) -> Result<bool, Box<dyn Error + Send + Sync>> {
        self.throttle.reset(&[ThrottledTask::FetchNftAsset { asset_id: &asset_id.to_string() }]).await?;
        self.fetch_nft_asset(asset_id).await
    }

    pub async fn refresh_transaction(&self, request: TransactionIdRequest) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.stream_producer.publish_fetch_transactions(request.chain, FetchTransactionsPayload::Transaction(request)).await?;
        Ok(())
    }
}

fn address_fetches(address: &ChainAddress) -> [ThrottledTask<'_>; 5] {
    let (chain, address) = (address.chain.as_ref(), address.address.as_str());
    [
        ThrottledTask::FetchCoinAddresses { chain, address },
        ThrottledTask::FetchTokenAddresses { chain, address },
        ThrottledTask::FetchNftAssetsAddresses { chain, address },
        ThrottledTask::FetchAddressTransactions { chain, address },
        ThrottledTask::FetchBalanceChanges { chain, address },
    ]
}

#[cfg(test)]
mod tests {
    use primitives::{Chain, ChainAddress};

    use super::address_fetches;
    use cacher::ThrottledTask;

    #[test]
    fn test_address_fetches() {
        let address = ChainAddress::new(Chain::Ethereum, "0x123".to_string());
        let (chain, address_value) = ("ethereum", "0x123");

        assert_eq!(
            address_fetches(&address),
            [
                ThrottledTask::FetchCoinAddresses { chain, address: address_value },
                ThrottledTask::FetchTokenAddresses { chain, address: address_value },
                ThrottledTask::FetchNftAssetsAddresses { chain, address: address_value },
                ThrottledTask::FetchAddressTransactions { chain, address: address_value },
                ThrottledTask::FetchBalanceChanges { chain, address: address_value },
            ]
        );
    }
}
