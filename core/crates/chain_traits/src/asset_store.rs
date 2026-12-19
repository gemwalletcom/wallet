use std::error::Error;

use async_trait::async_trait;
use primitives::{Asset, AssetId};

#[async_trait]
pub trait AssetStore: Send + Sync {
    async fn get_assets(&self, asset_ids: Vec<AssetId>) -> Result<Vec<Asset>, Box<dyn Error + Send + Sync>>;
}

#[derive(Default)]
pub struct InMemoryAssetStore {
    pub(crate) assets: Vec<Asset>,
}

#[async_trait]
impl AssetStore for InMemoryAssetStore {
    async fn get_assets(&self, asset_ids: Vec<AssetId>) -> Result<Vec<Asset>, Box<dyn Error + Send + Sync>> {
        Ok(self.assets.iter().filter(|asset| asset_ids.contains(&asset.id)).cloned().collect())
    }
}
