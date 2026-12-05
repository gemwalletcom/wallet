use std::collections::HashMap;
use std::sync::Mutex;

use primitives::unix_seconds;

use super::{GemPreferencesService, GemPreferencesStore, GemSecureStore, NOTIFICATIONS_ASKED_AT};
use crate::services::error::GemServiceError;

impl GemPreferencesService {
    pub fn set_notifications_asked_days_ago(&self, days: u64) {
        let asked_at = unix_seconds().unwrap() - days * 24 * 60 * 60;
        self.store.set(NOTIFICATIONS_ASKED_AT.to_string(), asked_at.to_string()).unwrap();
    }
}

#[derive(Default)]
pub struct MemoryPreferencesStore {
    pub values: Mutex<HashMap<String, String>>,
}

impl GemPreferencesStore for MemoryPreferencesStore {
    fn get(&self, key: String) -> Option<String> {
        self.values.lock().unwrap().get(&key).cloned()
    }

    fn set(&self, key: String, value: String) -> Result<(), GemServiceError> {
        self.values.lock().unwrap().insert(key, value);
        Ok(())
    }

    fn remove(&self, key: String) -> Result<(), GemServiceError> {
        self.values.lock().unwrap().remove(&key);
        Ok(())
    }

    fn clear(&self) -> Result<(), GemServiceError> {
        self.values.lock().unwrap().clear();
        Ok(())
    }
}

#[derive(Default)]
pub struct MemorySecureStore {
    pub values: Mutex<HashMap<String, String>>,
    pub remove_error: Mutex<Option<GemServiceError>>,
}

impl GemSecureStore for MemorySecureStore {
    fn get(&self, key: String) -> Result<Option<String>, GemServiceError> {
        Ok(self.values.lock().unwrap().get(&key).cloned())
    }

    fn set(&self, key: String, value: String) -> Result<(), GemServiceError> {
        self.values.lock().unwrap().insert(key, value);
        Ok(())
    }

    fn remove(&self, key: String) -> Result<(), GemServiceError> {
        if let Some(error) = self.remove_error.lock().unwrap().clone() {
            return Err(error);
        }
        self.values.lock().unwrap().remove(&key);
        Ok(())
    }
}
