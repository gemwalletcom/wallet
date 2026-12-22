use std::error::Error;
use std::time::Duration;

use async_trait::async_trait;
use primitives::{CacheFuture, Chain, NFTAssetId};

use crate::{CacheKey, CacherClient};

#[async_trait]
pub trait NftAssetIdsCacher: Send + Sync {
    async fn get_or_set_asset_ids(&self, chain: Chain, address: &str, duration: Duration, request: CacheFuture<'_, Vec<NFTAssetId>>) -> Result<Vec<NFTAssetId>, Box<dyn Error + Send + Sync>>;
    async fn remove_asset_ids(&self, chain: Chain, addresses: &[String]) -> Result<usize, Box<dyn Error + Send + Sync>>;
}

#[async_trait]
impl NftAssetIdsCacher for CacherClient {
    async fn get_or_set_asset_ids(&self, chain: Chain, address: &str, duration: Duration, request: CacheFuture<'_, Vec<NFTAssetId>>) -> Result<Vec<NFTAssetId>, Box<dyn Error + Send + Sync>> {
        self.get_or_set_with_fallback(CacheKey::NftAssetIds(chain.as_ref(), address), duration, request).await
    }

    async fn remove_asset_ids(&self, chain: Chain, addresses: &[String]) -> Result<usize, Box<dyn Error + Send + Sync>> {
        self.delete(&addresses.iter().map(|address| CacheKey::NftAssetIds(chain.as_ref(), address)).collect::<Vec<_>>()).await
    }
}
