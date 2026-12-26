use std::error::Error;

use async_trait::async_trait;
use primitives::Platform;

#[async_trait]
pub trait PushPlatformConfig: Send + Sync {
    async fn is_platform_enabled(&self, platform: Platform) -> Result<bool, Box<dyn Error + Send + Sync>>;
}

#[derive(Debug, Clone)]
pub struct PusherConfig {
    pub url: String,
    pub topic: String,
    pub enabled: bool,
}
