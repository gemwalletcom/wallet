use std::error::Error;
use std::sync::Arc;

use nft::{NFTProviderClient, NFTProviderConfig};

use super::repository::PostgresRepository;
use super::{FetchNftAssetConsumer, FetchNftAssetsAddressesConsumer, NFTClient};
use crate::Services;

impl Services {
    pub fn nft(&self) -> NFTClient {
        NFTClient::new(
            Arc::new(PostgresRepository::new(self.database())),
            NFTProviderClient::new(NFTProviderConfig::from_settings(&self.settings)),
            self.settings.nft.url.clone(),
        )
    }

    pub async fn fetch_nft_asset_consumer(&self) -> Result<FetchNftAssetConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchNftAssetConsumer {
            nft_client: self.nft(),
            throttle: self.cacher().await?,
        })
    }

    pub async fn fetch_nft_assets_addresses_consumer(&self) -> Result<FetchNftAssetsAddressesConsumer, Box<dyn Error + Send + Sync>> {
        Ok(FetchNftAssetsAddressesConsumer {
            throttle: self.cacher().await?,
            nft_client: self.nft(),
        })
    }
}
