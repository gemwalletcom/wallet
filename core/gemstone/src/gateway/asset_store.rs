use std::error::Error;
use std::sync::Arc;

use async_trait::async_trait;
use primitives::{Asset, AssetId};

use crate::services::assets::GemAssetStore;

pub(crate) struct AssetStoreWrapper {
    pub(crate) store: Arc<dyn GemAssetStore>,
}

#[async_trait]
impl chain_traits::AssetStore for AssetStoreWrapper {
    async fn get_assets(&self, asset_ids: Vec<AssetId>) -> Result<Vec<Asset>, Box<dyn Error + Send + Sync>> {
        self.store.get_assets(asset_ids).await.map_err(Into::into)
    }
}
