use std::error::Error;

use super::AuthClient;
use crate::Services;

impl Services {
    pub async fn auth(&self) -> Result<AuthClient, Box<dyn Error + Send + Sync>> {
        Ok(AuthClient::new(self.cacher().await?))
    }
}
