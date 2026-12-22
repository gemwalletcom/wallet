use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use nft::{NFTProviderClient, NFTProviderConfig};

use super::repository::PostgresRepository;
use super::{FetchNftAssetConsumer, FetchNftAssetsAddressesConsumer, NFTClient};
use crate::Services;

impl Services {
    pub fn nft(&self, cacher: CacherClient) -> NFTClient {
        NFTClient::new(
            Arc::new(PostgresRepository::new(self.database())),
            self.config(),
            NFTProviderClient::new(NFTProviderConfig::from_settings(&self.settings)),
            Arc::new(cacher),
            self.settings.nft.url.clone(),
        )
    }

    pub async fn fetch_nft_asset_consumer(&self) -> Result<FetchNftAssetConsumer, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        Ok(FetchNftAssetConsumer {
            nft_client: self.nft(cacher.clone()),
            throttle: cacher,
        })
    }

    pub async fn fetch_nft_assets_addresses_consumer(&self) -> Result<FetchNftAssetsAddressesConsumer, Box<dyn Error + Send + Sync>> {
        let cacher = self.cacher().await?;
        Ok(FetchNftAssetsAddressesConsumer {
            nft_client: self.nft(cacher.clone()),
            throttle: cacher,
        })
    }
}
