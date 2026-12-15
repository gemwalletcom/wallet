pub mod add;
pub mod config;
pub mod details;
pub mod filter;
pub mod icon;
pub mod model;
pub mod rules;
pub mod selection;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use crate::services::error::GemServiceError;
use std::sync::Arc;
use strum::IntoEnumIterator;

use primitives::{Asset, AssetBasic, AssetFull, AssetId, AssetPrice, AssetProperties, Chain, ConfigVersions, DateTime, FiatAssets, FiatQuoteType, Wallet, WalletId};

pub use add::GemAddAssetService;
pub use details::GemAssetDetailsService;
pub use model::{
    AssetList, GemAssetAction, GemAssetDetails, GemAssetDetailsInput, GemAssetDetailsState, GemAssetFilter, GemAssetNetworkDestination, GemHeaderButton, GemHeaderButtonKind, GemPriceRow, GemSelectAssetFlow, GemSelectAssetType,
    GemSelectRowAction, GemWalletSearchLimits,
};
pub use selection::GemAssetSelectionService;
pub use store::GemAssetStore;

use crate::api::{GemApiClient, GemApiError};
use crate::gateway::GemGateway;
use crate::services::clock::is_outdated;
use crate::services::collections::missing;
use crate::services::preferences::GemPreferencesService;
use crate::services::price::GemPriceService;

#[derive(uniffi::Object)]
pub struct GemAssetsService {
    api: Arc<GemApiClient>,
    gateway: Arc<GemGateway>,
    store: Arc<dyn GemAssetStore>,
    price: Arc<GemPriceService>,
    preferences: Arc<GemPreferencesService>,
}

#[uniffi::export]
impl GemAssetsService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemApiClient>, gateway: Arc<GemGateway>, store: Arc<dyn GemAssetStore>, price: Arc<GemPriceService>, preferences: Arc<GemPreferencesService>) -> Self {
        Self { api, gateway, store, price, preferences }
    }

    pub async fn ensure_asset(&self, asset_id: AssetId) -> Result<Asset, GemServiceError> {
        if let Some(asset) = self.stored_asset(&asset_id).await? {
            return Ok(asset);
        }
        self.sync_missing_assets(vec![asset_id.clone()]).await?;
        self.stored_asset(&asset_id).await?.ok_or_else(|| GemServiceError::NotFound { msg: format!("asset not found: {asset_id}") })
    }
}

impl GemAssetsService {
    pub async fn wallet_assets(&self, wallet_id: WalletId, filters: Vec<GemAssetFilter>) -> Result<Vec<Asset>, GemServiceError> {
        self.store.get_wallet_assets(wallet_id, filters).await
    }

    pub fn is_token_address(&self, chain: Chain, token_id: &str) -> Result<bool, GemServiceError> {
        Ok(self.gateway.get_is_token_address(chain, token_id.to_string())?)
    }

    pub async fn ensure_token_asset(&self, asset_id: AssetId) -> Result<Asset, GemServiceError> {
        if asset_id.is_native_mirror() {
            return Err(GemServiceError::Unsupported {
                msg: format!("{asset_id} mirrors the native coin"),
            });
        }
        match self.ensure_asset(asset_id.clone()).await {
            Ok(asset) => Ok(asset),
            Err(error) if asset_id.is_native() => Err(error),
            Err(_) => self.node_token_asset(asset_id).await,
        }
    }

    pub async fn wallet_asset(&self, wallet: &Wallet, asset_id: AssetId) -> Result<Option<Asset>, GemServiceError> {
        if !rules::can_open(wallet, &asset_id) {
            return Ok(None);
        }
        match self.ensure_asset(asset_id).await {
            Ok(asset) => Ok(Some(asset)),
            Err(GemServiceError::NotFound { .. }) => Ok(None),
            Err(error) => Err(error),
        }
    }

    async fn sync_asset(&self, asset_id: AssetId) -> Result<AssetFull, GemServiceError> {
        let asset = self.get_asset(asset_id.clone()).await?;
        self.store.save_asset(asset.clone()).await?;
        let price = asset.price.as_ref().map(|price| AssetPrice::new(asset_id.clone(), price.price, price.price_change_percentage_24h, price.updated_at));
        self.price.update_asset_price(asset_id.clone(), price).await?;
        if let Some(market) = asset.market.clone() {
            self.price.update_market(asset_id, market).await?;
        }
        Ok(asset)
    }

    pub async fn save_assets(&self, assets: Vec<AssetBasic>) -> Result<(), GemServiceError> {
        if assets.is_empty() {
            return Ok(());
        }
        let stored = self.store.get_asset_basics(assets.iter().map(|basic| basic.asset.id.clone()).collect()).await?;
        let changed = rules::changed_assets(assets, &stored);
        if changed.is_empty() {
            return Ok(());
        }
        self.store.save_assets(changed).await
    }

    pub async fn update_asset(&self, asset_id: AssetId) -> Result<(), GemServiceError> {
        if !is_outdated(self.preferences.get_asset_updated_at(&asset_id), DateTime::now().timestamp(), rules::ASSET_UPDATE_INTERVAL_SECONDS) {
            return Ok(());
        }
        let asset = self.sync_asset(asset_id.clone()).await?;
        let associations: Vec<AssetId> = asset.associations.into_iter().map(|association| association.asset_id).collect();
        if !associations.is_empty() {
            self.sync_missing_assets(associations).await?;
        }
        self.preferences.set_asset_updated_at(&asset_id, DateTime::now().timestamp())
    }

    pub async fn sync_missing_assets(&self, asset_ids: Vec<AssetId>) -> Result<Vec<AssetId>, GemServiceError> {
        let existing = self.store.get_asset_ids(asset_ids.clone()).await?;
        let missing_ids = missing(asset_ids, existing);
        if missing_ids.is_empty() {
            return Ok(vec![]);
        }
        self.sync_assets(missing_ids).await
    }

    async fn sync_assets(&self, asset_ids: Vec<AssetId>) -> Result<Vec<AssetId>, GemServiceError> {
        let assets = self.api.client.get_assets(asset_ids, None).await.map_err(GemApiError::from)?;
        let asset_ids = assets.iter().map(|asset| asset.asset.id.clone()).collect();
        self.store.save_assets(assets.clone()).await?;
        self.price.update_prices(rules::asset_prices(&assets)).await?;
        Ok(asset_ids)
    }

    pub(crate) async fn ensure_simulation_assets(&self, asset_ids: Vec<AssetId>) -> Result<Vec<AssetBasic>, GemServiceError> {
        let existing = self.store.get_asset_ids(asset_ids.clone()).await?;
        let missing_ids = missing(asset_ids.clone(), existing);
        if missing_ids.is_empty() {
            return self.store.get_asset_basics(asset_ids).await;
        }
        let synced = self.sync_assets(missing_ids.clone()).await.unwrap_or_default();
        for asset_id in missing(missing_ids, synced) {
            let _ = self.node_token_asset(asset_id).await;
        }
        self.store.get_asset_basics(asset_ids).await
    }

    async fn node_token_asset(&self, asset_id: AssetId) -> Result<Asset, GemServiceError> {
        let Some(token_id) = asset_id.token_id.clone() else {
            return Err(GemServiceError::NotFound { msg: format!("asset not found: {asset_id}") });
        };
        let asset = self.gateway.get_token_data(asset_id.chain, token_id).await?;
        self.store.save_assets(vec![rules::default_asset_basic(asset.clone())]).await?;
        Ok(asset)
    }

    pub async fn stored_asset_ids(&self, asset_ids: Vec<AssetId>) -> Result<Vec<AssetId>, GemServiceError> {
        self.store.get_asset_ids(asset_ids).await
    }

    pub async fn assets(&self, asset_ids: Vec<AssetId>) -> Result<Vec<Asset>, GemServiceError> {
        self.store.get_assets(asset_ids).await
    }

    pub async fn asset_basics(&self, asset_ids: Vec<AssetId>) -> Result<Vec<AssetBasic>, GemServiceError> {
        self.store.get_asset_basics(asset_ids).await
    }

    pub async fn asset_properties(&self, asset_id: AssetId) -> Result<Option<AssetProperties>, GemServiceError> {
        Ok(self.store.get_asset_basics(vec![asset_id]).await?.into_iter().next().map(|basic| basic.properties))
    }

    pub async fn get_asset(&self, asset_id: AssetId) -> Result<AssetFull, GemApiError> {
        Ok(self.api.client.get_asset(asset_id).await?)
    }

    pub async fn sync_availability(&self, versions: ConfigVersions) -> Result<(), GemServiceError> {
        let results = futures::future::join_all(rules::asset_list_versions(&versions).into_iter().map(|(list, remote_version)| self.sync_availability_list(list, remote_version))).await;
        for result in results {
            result?;
        }
        Ok(())
    }

    async fn sync_availability_list(&self, list: AssetList, remote_version: i32) -> Result<(), GemServiceError> {
        if !rules::is_asset_list_outdated(self.preferences.get_assets_version(list).as_deref(), remote_version) {
            return Ok(());
        }
        let assets = match list {
            AssetList::Buy => self.get_fiat_assets(FiatQuoteType::Buy).await?,
            AssetList::Sell => self.get_fiat_assets(FiatQuoteType::Sell).await?,
            AssetList::Swap => self.get_swap_assets().await?,
        };
        let asset_ids = rules::asset_ids(&assets.asset_ids);
        self.sync_missing_assets(asset_ids.clone()).await?;
        match list {
            AssetList::Buy => self.store.set_buyable_assets(asset_ids).await?,
            AssetList::Sell => self.store.set_sellable_assets(asset_ids).await?,
            AssetList::Swap => {}
        }
        self.preferences.set_assets_version(list, assets.version.to_string())
    }

    pub async fn search_tokens(&self, token_id: String, chains: Vec<Chain>) -> Result<Vec<AssetBasic>, GemServiceError> {
        let lookups = chains.into_iter().filter(|chain| chain.default_asset_type().is_some()).map(|chain| {
            let token_id = token_id.clone();
            async move {
                if self.is_token_address(chain, &token_id).ok()? {
                    let asset = self.gateway.get_token_data(chain, token_id).await.ok()?;
                    (!asset.id.is_native_mirror()).then_some(asset)
                } else {
                    None
                }
            }
        });
        let tokens: Vec<Asset> = futures::future::join_all(lookups).await.into_iter().flatten().collect();
        if tokens.is_empty() {
            return Ok(vec![]);
        }
        let asset_ids: Vec<AssetId> = tokens.iter().map(|asset| asset.id.clone()).collect();
        let stored = self.store.get_asset_basics(asset_ids.clone()).await?;
        let missing_ids = missing(asset_ids, stored.iter().map(|basic| basic.asset.id.clone()));
        let synced = if missing_ids.is_empty() { vec![] } else { self.api.client.get_assets(missing_ids, None).await.unwrap_or_default() };
        Ok(rules::merge_assets(stored.into_iter().chain(synced).collect(), tokens.into_iter().map(rules::default_asset_basic).collect()))
    }

    pub async fn ensure_default_assets(&self) -> Result<(), GemServiceError> {
        let assets = rules::default_assets();
        let stored = self.store.get_asset_basics(assets.iter().map(|asset| asset.asset.id.clone()).collect()).await?;
        let changed = rules::changed_assets(rules::with_chain_flags(&stored), &stored);
        if !changed.is_empty() {
            self.store.save_assets(changed).await?;
        }
        let missing = rules::missing_assets(assets, stored.into_iter().map(|basic| basic.asset.id).collect());
        if missing.is_empty() {
            return Ok(());
        }
        self.store.save_assets(missing).await?;
        AssetList::iter().try_for_each(|list| self.preferences.remove_assets_version(list))
    }

    pub async fn get_fiat_assets(&self, quote_type: FiatQuoteType) -> Result<FiatAssets, GemApiError> {
        Ok(self.api.client.get_fiat_assets(quote_type).await?)
    }

    pub async fn get_swap_assets(&self) -> Result<FiatAssets, GemApiError> {
        Ok(self.api.client.get_swap_assets().await?)
    }

    async fn stored_asset(&self, asset_id: &AssetId) -> Result<Option<Asset>, GemServiceError> {
        Ok(self.assets(vec![asset_id.clone()]).await?.into_iter().next())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::assets::testkit::MemoryAssetStore;
    use crate::services::price::testkit::MemoryPriceStore;
    use crate::testkit::TestAlienProvider;
    use futures::executor::block_on;
    use primitives::AssetRank;
    use primitives::asset_constants::{ARC_USDC_TOKEN_ID, ETHEREUM_USDT_ASSET_ID};

    #[test]
    fn test_saving_assets_writes_only_what_the_store_does_not_already_hold() {
        block_on(async {
            let store = Arc::new(MemoryAssetStore::default());
            let service = GemAssetsService::mock(Arc::new(TestAlienProvider::with_status(503)), store.clone());
            let mut ethereum = rules::default_asset_basic(Asset::from_chain(Chain::Ethereum));
            ethereum.properties.has_price = true;
            assert_ne!(ethereum.score.rank_type, AssetRank::Unknown, "the backend names a rank type the apps never receive");

            service.save_assets(vec![ethereum.clone()]).await.unwrap();
            service.save_assets(vec![ethereum.clone()]).await.unwrap();

            assert_eq!(store.asset_writes.lock().unwrap().len(), 1, "an identical sync writes no rows");

            let mut reranked = ethereum.clone();
            reranked.score.rank += 5;
            service.save_assets(vec![reranked.clone(), ethereum.clone()]).await.unwrap();

            let writes = store.asset_writes.lock().unwrap();
            assert_eq!(writes.len(), 2);
            assert_eq!(writes[1], vec![reranked], "only the row that changed is written");
        })
    }

    #[test]
    fn test_assets_added_by_an_update_have_the_asset_lists_applied_again() {
        block_on(async {
            let store = Arc::new(MemoryAssetStore {
                assets: std::sync::Mutex::new(rules::default_assets().into_iter().filter(|basic| basic.asset.id.chain != Chain::Arc).collect()),
                ..MemoryAssetStore::default()
            });
            let service = GemAssetsService::mock(Arc::new(TestAlienProvider::offline()), store);
            let store_versions = || AssetList::iter().for_each(|list| service.preferences.set_assets_version(list, "1".to_string()).unwrap());
            let stored_versions = || AssetList::iter().map(|list| service.preferences.get_assets_version(list)).collect::<Vec<_>>();
            store_versions();

            service.ensure_default_assets().await.unwrap();
            assert_eq!(stored_versions(), vec![None, None, None], "a new chain's coins get the buy, sell and swap lists on the same start");

            store_versions();
            service.ensure_default_assets().await.unwrap();
            assert_eq!(stored_versions(), vec![Some("1".to_string()); 3], "a start that adds nothing keeps the applied lists");
        })
    }

    #[test]
    fn test_a_stored_coin_takes_the_stake_and_swap_its_chain_gained_in_an_update() {
        block_on(async {
            let solana = AssetId::from_chain(Chain::Solana);
            let stored = rules::default_assets()
                .into_iter()
                .map(|basic| {
                    if basic.asset.id != solana {
                        return basic;
                    }
                    AssetBasic {
                        properties: AssetProperties {
                            is_stakeable: false,
                            is_swapable: false,
                            ..basic.properties.clone()
                        },
                        ..basic
                    }
                })
                .collect();
            let store = Arc::new(MemoryAssetStore {
                assets: std::sync::Mutex::new(stored),
                ..MemoryAssetStore::default()
            });
            let service = GemAssetsService::mock(Arc::new(TestAlienProvider::offline()), store.clone());
            AssetList::iter().for_each(|list| service.preferences.set_assets_version(list, "1".to_string()).unwrap());

            service.ensure_default_assets().await.unwrap();
            service.ensure_default_assets().await.unwrap();

            let properties = store.assets.lock().unwrap().iter().find(|basic| basic.asset.id == solana).unwrap().properties.clone();
            assert!(properties.is_stakeable && properties.is_swapable);
            let writes: Vec<Vec<AssetId>> = store.asset_writes.lock().unwrap().iter().map(|write| write.iter().map(|basic| basic.asset.id.clone()).collect()).collect();
            assert_eq!(writes, vec![vec![solana]], "only the changed coin is written, and a start with nothing changed writes nothing");
            let versions: Vec<_> = AssetList::iter().map(|list| service.preferences.get_assets_version(list)).collect();
            assert_eq!(versions, vec![Some("1".to_string()); 3], "a flag change does not apply the asset lists again");
        })
    }

    #[test]
    fn test_a_simulation_review_opens_when_a_token_cannot_be_read() {
        block_on(async {
            let ethereum = Asset::from_chain(Chain::Ethereum);
            let store = Arc::new(MemoryAssetStore {
                assets: std::sync::Mutex::new(vec![rules::default_asset_basic(ethereum.clone())]),
                ..MemoryAssetStore::default()
            });
            let service = GemAssetsService::mock(Arc::new(TestAlienProvider::offline()), store.clone());
            let unverified = AssetId::from_token(Chain::Ethereum, "0x1234567890123456789012345678901234567890");

            let assets = service.ensure_simulation_assets(vec![ethereum.id.clone(), unverified]).await.unwrap();

            assert_eq!(assets, vec![rules::default_asset_basic(ethereum)]);
            assert!(store.asset_writes.lock().unwrap().is_empty(), "an unreadable token is not stored");
        })
    }

    #[test]
    fn test_an_asset_is_updated_at_most_once_an_hour() {
        block_on(async {
            let token = AssetId::from_token(Chain::Ethereum, "0xdAC17F958D2ee523a2206206994597C13D831ec7");
            let now = DateTime::now().timestamp();

            let never = Arc::new(TestAlienProvider::offline());
            let _ = GemAssetsService::mock(never.clone(), Arc::new(MemoryAssetStore::default())).update_asset(token.clone()).await;
            assert!(!never.requested_paths().is_empty(), "an asset that was never fully updated is asked for");

            let fresh = Arc::new(TestAlienProvider::offline());
            let service = GemAssetsService::mock(fresh.clone(), Arc::new(MemoryAssetStore::default()));
            service.preferences.set_asset_updated_at(&token, now - 3_599).unwrap();
            service.update_asset(token.clone()).await.unwrap();
            assert!(fresh.requested_paths().is_empty(), "an asset updated within the hour is not asked for again");

            let stale = Arc::new(TestAlienProvider::offline());
            let service = GemAssetsService::mock(stale.clone(), Arc::new(MemoryAssetStore::default()));
            service.preferences.set_asset_updated_at(&token, now - 3_600).unwrap();
            let _ = service.update_asset(token).await;
            assert!(!stale.requested_paths().is_empty(), "an hour later the whole asset is asked for again");
        })
    }

    #[test]
    fn test_a_simulation_token_is_checked_once_and_asked_for_once() {
        block_on(async {
            let provider = Arc::new(TestAlienProvider::with_json(200, USDT_RESPONSE));
            let store = Arc::new(MemoryAssetStore::default());
            let service = GemAssetsService::mock(provider.clone(), store.clone());
            let usdt = AssetId::from_token(Chain::Ethereum, "0xdAC17F958D2ee523a2206206994597C13D831ec7");

            let assets = service.ensure_simulation_assets(vec![usdt.clone()]).await.unwrap();

            assert_eq!(
                assets.iter().map(|basic| (basic.asset.id.clone(), basic.score.rank)).collect::<Vec<_>>(),
                vec![(usdt, 34)],
                "the review reads the backend score"
            );
            assert_eq!(*store.id_reads.lock().unwrap(), 1, "the existence read is not repeated");
            assert_eq!(provider.requested_paths().len(), 1, "one backend request covers the missing token");
        })
    }

    const USDT_RESPONSE: &str = include_str!("../../../../crates/gem_api/testdata/assets_usdt.json");

    #[test]
    fn test_ensure_token_asset_keeps_the_backend_properties() {
        block_on(async {
            let provider = Arc::new(TestAlienProvider::with_json(200, USDT_RESPONSE));
            let store = Arc::new(MemoryAssetStore::default());
            let service = GemAssetsService::mock(provider.clone(), store.clone());

            let asset = service.ensure_token_asset(ETHEREUM_USDT_ASSET_ID.clone()).await.unwrap();

            let saved = store.assets.lock().unwrap().clone();
            assert_eq!(asset.symbol, "USDT");
            assert_eq!(saved.len(), 1);
            assert_eq!((saved[0].score.rank, saved[0].properties.is_buyable, saved[0].properties.earn_apr), (34, true, Some(4.68)));
            assert_eq!(provider.requested_paths(), vec!["/v1/assets".to_string()]);
        });
    }

    #[test]
    fn test_sync_missing_assets_returns_the_ids_of_the_batch_it_saved() {
        block_on(async {
            let provider = Arc::new(TestAlienProvider::with_json(200, USDT_RESPONSE));
            let store = Arc::new(MemoryAssetStore::default());
            let prices = Arc::new(MemoryPriceStore::default());
            let service = GemAssetsService::mock_with_price_store(provider.clone(), store.clone(), prices.clone());

            let ids = service.sync_missing_assets(vec![ETHEREUM_USDT_ASSET_ID.clone(), ETHEREUM_USDT_ASSET_ID.clone()]).await.unwrap();

            assert_eq!(ids, vec![ETHEREUM_USDT_ASSET_ID.clone()], "a duplicated request is asked for and returned once");
            let saved = store.assets.lock().unwrap().clone();
            assert_eq!(saved.len(), 1);
            assert_eq!(saved[0].score.rank, 34, "the saved batch keeps the backend metadata");
            assert_eq!(
                *prices.prices.lock().unwrap(),
                vec![AssetPrice::new(ETHEREUM_USDT_ASSET_ID.clone(), 0.9998, -0.01, DateTime::parse_rfc3339("2026-09-27T22:44:30Z").unwrap())],
                "the batch sync saves the prices the backend attaches, like the single sync and search do"
            );
            assert!(service.sync_missing_assets(vec![ETHEREUM_USDT_ASSET_ID.clone()]).await.unwrap().is_empty(), "a stored asset is no longer missing");
        });
    }

    #[test]
    fn test_ensure_token_asset_refuses_the_token_mirroring_the_native_coin() {
        block_on(async {
            let provider = Arc::new(TestAlienProvider::with_json(200, USDT_RESPONSE));
            let store = Arc::new(MemoryAssetStore::default());
            let service = GemAssetsService::mock(provider.clone(), store.clone());

            let mirror = AssetId::from_token(Chain::Arc, ARC_USDC_TOKEN_ID);

            let error = service.ensure_token_asset(mirror.clone()).await.unwrap_err();

            assert_eq!(
                error,
                GemServiceError::Unsupported {
                    msg: format!("{mirror} mirrors the native coin")
                }
            );
            assert!(provider.requested_paths().is_empty());
        });
    }

    #[test]
    fn test_ensure_token_asset_asks_the_node_only_after_the_backend() {
        block_on(async {
            let provider = Arc::new(TestAlienProvider::with_status(404));
            let store = Arc::new(MemoryAssetStore::default());
            let service = GemAssetsService::mock(provider.clone(), store.clone());

            let result = service.ensure_token_asset(ETHEREUM_USDT_ASSET_ID.clone()).await;

            assert!(result.is_err());
            assert!(store.assets.lock().unwrap().is_empty());
            assert_eq!(provider.requested_paths(), vec!["/v1/assets".to_string(), crate::services::node::rules::fallback_node(Chain::Ethereum).url]);
        });
    }
}
