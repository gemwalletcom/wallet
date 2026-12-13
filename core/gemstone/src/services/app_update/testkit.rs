use std::sync::Arc;

use primitives::{ConfigResponse, PlatformStore};

use super::GemAppUpdateService;
use crate::alien::AlienProvider;
use crate::api::GemApiClient;
use crate::services::config::GemConfigService;
use crate::services::preferences::{GemPreferencesService, testkit::MemoryPreferencesStore};

impl GemAppUpdateService {
    pub fn mock(provider: Arc<dyn AlienProvider>, stored: ConfigResponse) -> Self {
        let preferences = Arc::new(GemPreferencesService::new(Arc::new(MemoryPreferencesStore::default())));
        preferences.set_config(&stored).unwrap();
        let config = GemConfigService::new(Arc::new(GemApiClient::new(provider)), preferences.clone(), PlatformStore::AppStore);
        Self::new(Arc::new(config), preferences)
    }
}
