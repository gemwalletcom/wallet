use std::{error::Error, sync::Mutex, time::Duration};

use async_trait::async_trait;
use cacher::AssetCatalogCacher;
use primitives::fiat_assets::AssetCatalog;

#[derive(Default)]
pub(crate) struct MemoryAssetCatalogCacher {
    catalog: Mutex<Option<AssetCatalog>>,
    ttl: Mutex<Option<Duration>>,
}

impl MemoryAssetCatalogCacher {
    pub(crate) fn ttl(&self) -> Option<Duration> {
        *self.ttl.lock().unwrap()
    }
}

#[async_trait]
impl AssetCatalogCacher for MemoryAssetCatalogCacher {
    async fn asset_catalog(&self) -> Result<Option<AssetCatalog>, Box<dyn Error + Send + Sync>> {
        Ok(self.catalog.lock().unwrap().clone())
    }

    async fn set_asset_catalog(&self, catalog: &AssetCatalog, ttl: Duration) -> Result<(), Box<dyn Error + Send + Sync>> {
        *self.catalog.lock().unwrap() = Some(catalog.clone());
        *self.ttl.lock().unwrap() = Some(ttl);
        Ok(())
    }

    async fn delete_asset_catalog(&self) -> Result<(), Box<dyn Error + Send + Sync>> {
        *self.catalog.lock().unwrap() = None;
        Ok(())
    }
}
