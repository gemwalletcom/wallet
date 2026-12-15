use std::error::Error;
use std::sync::Arc;

use config_keys::ConfigKey;
use search_index::{SearchIndexClient, SearchIndexConfig};

use super::repository::{PostgresRepository, Repository};
use super::{AssetListsIndexUpdater, AssetsIndexUpdater, NftsIndexUpdater, PerpetualsIndexUpdater, SearchSyncClient};
use crate::{ConfigCacher, Services};

#[derive(Clone)]
pub struct SearchJobs {
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
    search_index: SearchIndexClient,
}

impl SearchJobs {
    pub fn assets_index_updater(&self) -> AssetsIndexUpdater {
        AssetsIndexUpdater::new(self.repository.clone(), self.config.clone(), self.sync_client())
    }

    pub fn asset_lists_index_updater(&self) -> AssetListsIndexUpdater {
        AssetListsIndexUpdater::new(self.repository.clone(), self.search_index.clone())
    }

    pub fn perpetuals_index_updater(&self) -> PerpetualsIndexUpdater {
        PerpetualsIndexUpdater::new(self.repository.clone(), self.sync_client())
    }

    pub fn nfts_index_updater(&self) -> NftsIndexUpdater {
        NftsIndexUpdater::new(self.repository.clone(), self.sync_client())
    }

    fn sync_client(&self) -> SearchSyncClient {
        SearchSyncClient::new(self.config.clone(), self.search_index.clone())
    }
}

impl Services {
    pub async fn search_index(&self) -> Result<SearchIndexClient, Box<dyn Error + Send + Sync>> {
        let config = SearchIndexConfig {
            batch_size: self.config().get_usize(ConfigKey::SearchIndexBatchSize).await?,
        };
        Ok(SearchIndexClient::new(&self.settings.meilisearch.url, &self.settings.meilisearch.key, config))
    }

    pub async fn search_jobs(&self) -> Result<SearchJobs, Box<dyn Error + Send + Sync>> {
        Ok(SearchJobs {
            repository: Arc::new(PostgresRepository::new(self.database())),
            config: self.config(),
            search_index: self.search_index().await?,
        })
    }
}
