pub mod collectible;
pub mod model;
pub mod rules;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use crate::models::state::{GemLoadState, GemRefreshResult};
use crate::services::error::GemServiceError;
use std::future::Future;
use std::sync::Arc;

use primitives::{NFTAssetData, NFTAssetId, NFTData, ReportNft, WalletId, WalletType};

pub use collectible::GemCollectibleService;
pub use model::{GemCollectibleAttribute, GemCollectibleAttributeValue, GemCollectibleDetails, GemCollectibleSection, GemNftItem, GemNftList, GemNftListScreen};
pub use store::GemNftStore;

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::wallet::rules::show_collections;
use crate::services::wallet_preferences::{GemDiscoveryStep, GemWalletPreferencesService};
use crate::services::wallet_session::GemWalletSessionService;

#[derive(uniffi::Object)]
pub struct GemNftService {
    api: Arc<GemDeviceApiClient>,
    store: Arc<dyn GemNftStore>,
    session: Arc<GemWalletSessionService>,
    preferences: Arc<GemWalletPreferencesService>,
}

#[uniffi::export]
impl GemNftService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, store: Arc<dyn GemNftStore>, session: Arc<GemWalletSessionService>, preferences: Arc<GemWalletPreferencesService>) -> Self {
        Self { api, store, session, preferences }
    }

    pub async fn refresh(&self, has_content: bool) -> GemRefreshResult {
        GemRefreshResult::new(self.sync().await, has_content)
    }

    pub async fn ensure_asset(&self, asset_id: NFTAssetId) -> Result<NFTAssetData, GemServiceError> {
        cached_or_loaded(self.store.as_ref(), asset_id.clone(), async move { Ok(self.api.client.get_nft_asset(asset_id).await.map_err(GemApiError::from)?) }).await
    }

    pub fn list_screen(&self, data: Vec<NFTData>, list: GemNftList, state: GemLoadState, wallet_type: WalletType) -> GemNftListScreen {
        rules::list_screen(data, list, state, &wallet_type)
    }
}

async fn cached_or_loaded<F>(store: &dyn GemNftStore, asset_id: NFTAssetId, load: F) -> Result<NFTAssetData, GemServiceError>
where
    F: Future<Output = Result<NFTAssetData, GemServiceError>>,
{
    if let Some(data) = store.get_asset_data(asset_id).await? {
        return Ok(data);
    }
    let data = load.await?;
    store.save_asset(data.clone()).await?;
    Ok(data)
}

impl GemNftService {
    pub async fn refresh_asset(&self, wallet_id: WalletId, asset_id: NFTAssetId) -> Result<(), GemServiceError> {
        self.api.client.refresh_nft_asset(wallet_id.id(), asset_id).await.map_err(GemApiError::from)?;
        Ok(())
    }

    pub async fn report(&self, report: ReportNft) -> Result<(), GemServiceError> {
        self.api.client.report_nft(report).await.map_err(GemApiError::from)?;
        Ok(())
    }

    pub async fn ensure_wallet(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        if self.preferences.is_initial_load_completed(wallet_id.clone(), GemDiscoveryStep::Nfts) {
            return Ok(());
        }
        self.sync_wallet(wallet_id).await
    }

    pub async fn sync_wallet(&self, wallet_id: WalletId) -> Result<(), GemServiceError> {
        let Some(wallet) = self.session.get_wallet(wallet_id.clone()).await? else {
            return Ok(());
        };
        if !show_collections(wallet.wallet_type, &wallet.chains()) {
            return Ok(());
        }
        let data = self.api.client.get_nft_assets(wallet_id.id()).await.map_err(GemApiError::from)?;
        self.store.save_nfts(wallet_id.clone(), data).await?;
        self.preferences.set_initial_load_completed(wallet_id, GemDiscoveryStep::Nfts)
    }
}

impl GemNftService {
    async fn sync(&self) -> Result<(), GemServiceError> {
        self.sync_wallet(self.session.current_wallet_id()?).await
    }
}

#[cfg(test)]
mod tests {
    use super::testkit::MemoryNftStore;
    use super::*;
    use crate::services::asset_discovery::testkit::DiscoveryTestkit;
    use crate::testkit::TestAlienProvider;
    use primitives::{Chain, NFTCollection, VerificationStatus, Wallet};
    use std::sync::Mutex;

    #[test]
    fn test_cached_asset_skips_loading() {
        let store = MemoryNftStore {
            cached: Some(NFTAssetData {
                collection: NFTCollection::mock_with("cached", VerificationStatus::Verified),
                ..NFTAssetData::mock()
            }),
            ..Default::default()
        };
        let loaded = Mutex::new(false);

        let data = futures::executor::block_on(cached_or_loaded(&store, NFTAssetId::mock(), async {
            *loaded.lock().unwrap() = true;
            Ok(NFTAssetData {
                collection: NFTCollection::mock_with("remote", VerificationStatus::Verified),
                ..NFTAssetData::mock()
            })
        }))
        .unwrap();

        assert_eq!(data.collection.name, "cached");
        assert!(!*loaded.lock().unwrap());
        assert!(store.added.lock().unwrap().is_empty());
    }

    #[test]
    fn test_missing_asset_is_loaded_and_added() {
        let store = MemoryNftStore::default();

        let data = futures::executor::block_on(cached_or_loaded(&store, NFTAssetId::mock(), async {
            Ok(NFTAssetData {
                collection: NFTCollection::mock_with("remote", VerificationStatus::Verified),
                ..NFTAssetData::mock()
            })
        }))
        .unwrap();

        assert_eq!(data.collection.name, "remote");
        assert_eq!(store.added.lock().unwrap().len(), 1);
    }

    #[test]
    fn test_sync_wallet_skips_wallet_without_collections() {
        let wallet = Wallet::mock_with_type(WalletType::Single, &[Chain::Bitcoin]);
        let testkit = DiscoveryTestkit::with_provider(Arc::new(TestAlienProvider::with_status(503)), wallet.clone());

        futures::executor::block_on(testkit.nft.sync_wallet(wallet.id)).unwrap();

        assert!(!testkit.provider.requested_paths().iter().any(|path| path.contains("devices/nft-assets")));
    }
}
