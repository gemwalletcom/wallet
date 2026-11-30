pub mod model;
mod rules;

use std::sync::Arc;

use primitives::Wallet;

use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::error::GemServiceError;
use crate::services::preferences::GemPreferencesService;
use crate::services::search::GemSearchService;
pub use model::{GemExplore, GemExploreAssetItem, GemExploreLayout, GemExploreList, GemExploreSection, GemExploreStat};

#[derive(uniffi::Object)]
pub struct GemExploreService {
    api: Arc<GemDeviceApiClient>,
    search: Arc<GemSearchService>,
    preferences: Arc<GemPreferencesService>,
}

#[uniffi::export]
impl GemExploreService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, search: Arc<GemSearchService>, preferences: Arc<GemPreferencesService>) -> Self {
        Self { api, search, preferences }
    }

    pub async fn refresh(&self, wallet: Wallet, explore: GemExplore) -> GemExplore {
        rules::refreshed(explore, self.load_sections(&wallet).await)
    }
}

impl GemExploreService {
    async fn load_sections(&self, wallet: &Wallet) -> Result<Vec<GemExploreSection>, GemServiceError> {
        let currency = self.preferences.get_currency();
        let response = self.api.client.get_explore(currency.as_ref().to_string()).await.map_err(GemApiError::from)?;
        self.search.add_assets(wallet, &rules::priced_assets(&response)).await?;
        Ok(rules::sections(&response, &currency))
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;

    use super::*;
    use crate::models::state::GemLoadState;
    use crate::services::preferences::testkit::MemoryPreferencesStore;
    use crate::services::search::testkit::SearchTestkit;
    use crate::testkit::TestAlienProvider;

    const EXPLORE: &str = include_str!("../../../../crates/gem_api/testdata/explore.json");

    fn explore_service(search: GemSearchService, provider: Arc<TestAlienProvider>) -> GemExploreService {
        GemExploreService::new(
            Arc::new(GemDeviceApiClient::mock(provider)),
            Arc::new(search),
            Arc::new(GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default()))),
        )
    }

    fn loading() -> GemExplore {
        GemExplore {
            state: GemLoadState::Loading,
            sections: vec![],
        }
    }

    #[test]
    fn test_refresh_saves_the_listed_assets_so_they_open() {
        block_on(async {
            let SearchTestkit {
                service: search,
                provider,
                wallet,
                asset_store,
                prices,
                balances,
                ..
            } = SearchTestkit::with_bodies(&[("/v1/devices/explore", EXPLORE)]);
            let service = explore_service(search, provider.clone());

            let explore = service.refresh(wallet.clone(), loading()).await;

            assert_eq!(explore.state, GemLoadState::Data);
            assert_eq!(explore.sections.len(), 3);
            assert_eq!(provider.requested_paths(), vec!["/v1/devices/explore?currency=USD".to_string()]);
            assert_eq!(asset_store.asset_writes.lock().unwrap().iter().flatten().count(), 2);
            assert_eq!(prices.prices.lock().unwrap().len(), 2);
            assert_eq!(balances.added_balances.lock().unwrap().first().map(|added| added.0.clone()), Some(wallet.id));
        })
    }

    #[test]
    fn test_a_failed_refresh_saves_nothing() {
        block_on(async {
            let SearchTestkit {
                service: search,
                provider,
                wallet,
                asset_store,
                ..
            } = SearchTestkit::with_status(503);
            let service = explore_service(search, provider);

            let explore = service.refresh(wallet, loading()).await;

            let GemLoadState::Error { .. } = explore.state else {
                panic!("a refresh with nothing on screen shows the error");
            };
            assert!(asset_store.asset_writes.lock().unwrap().is_empty());
        })
    }
}
