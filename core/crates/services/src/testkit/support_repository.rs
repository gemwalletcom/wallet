use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use primitives::Device;
use storage::DatabaseError;

use crate::support::repository::Repository;

#[derive(Default)]
pub(crate) struct MemorySupportRepository {
    sessions: Mutex<HashMap<i32, String>>,
}

#[async_trait]
impl Repository for MemorySupportRepository {
    async fn get_device(&self, _device_id: String) -> Result<Option<Device>, DatabaseError> {
        Ok(None)
    }

    async fn get_session_token(&self, device_id: i32) -> Result<Option<String>, DatabaseError> {
        Ok(self.sessions.lock().unwrap().get(&device_id).cloned())
    }

    async fn set_session_token(&self, device_id: i32, auth_token: String) -> Result<usize, DatabaseError> {
        self.sessions.lock().unwrap().insert(device_id, auth_token);
        Ok(1)
    }
}
