use std::error::Error;
use std::sync::Arc;

use async_trait::async_trait;
use gem_client::ClientExt;
use gem_reqwest::ReqwestClient;
use primitives::Platform;
use push_notification::{GorushNotification, GorushNotifications};

use crate::PushProvider;
use crate::config::{PushPlatformConfig, PusherConfig};
use crate::model::{PushResult, Response};
use crate::target::PusherTarget;

#[derive(Clone)]
pub struct PusherClient {
    client: ReqwestClient,
    topic: String,
    enabled: bool,
    platforms: Arc<dyn PushPlatformConfig>,
}

impl PusherClient {
    pub fn new(config: PusherConfig, platforms: Arc<dyn PushPlatformConfig>) -> Self {
        Self {
            client: ReqwestClient::new(config.url, gem_reqwest::reqwest_client()),
            topic: config.topic,
            enabled: config.enabled,
            platforms,
        }
    }

    async fn enabled_platforms(&self) -> Result<Vec<i32>, Box<dyn Error + Send + Sync>> {
        let mut enabled = Vec::new();
        for platform in Platform::all() {
            if self.enabled && self.platforms.is_platform_enabled(platform).await? {
                enabled.push(platform.as_i32());
            }
        }
        Ok(enabled)
    }

    fn get_topic(&self, platform: i32) -> Option<String> {
        match platform {
            1 => Some(self.topic.clone()),
            2 => None,
            _ => None,
        }
    }
}

#[async_trait]
impl PushProvider for PusherClient {
    async fn push_notifications(&self, notifications: Vec<GorushNotification>) -> Result<PushResult, Box<dyn Error + Send + Sync>> {
        let platforms = self.enabled_platforms().await?;
        let notifications: Vec<GorushNotification> = notifications
            .into_iter()
            .filter(|n| platforms.contains(&n.platform))
            .filter(|n| !n.tokens.is_empty() && n.tokens.iter().all(|t| !t.is_empty()))
            .map(|x| x.clone().with_topic(self.get_topic(x.platform)))
            .collect();

        if notifications.is_empty() {
            return Ok(PushResult {
                response: Response {
                    counts: 0,
                    logs: vec![],
                    success: "ok".to_string(),
                },
                notifications,
            });
        }

        let payload = GorushNotifications { notifications: notifications.clone() };
        let response: Response = self.client.post(PusherTarget::Push, &payload).await?;
        Ok(PushResult { response, notifications })
    }

    async fn is_device_token_valid(&self, token: &str, platform: i32) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let notification = GorushNotification::for_token_validation(token.to_string(), platform);
        let result = self.push_notifications(vec![notification]).await?;

        let has_invalid_token = result.response.logs.iter().any(push_notification::PushErrorLog::is_device_invalid);
        Ok(!has_invalid_token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct EnabledPlatforms(Vec<Platform>);

    #[async_trait]
    impl PushPlatformConfig for EnabledPlatforms {
        async fn is_platform_enabled(&self, platform: Platform) -> Result<bool, Box<dyn Error + Send + Sync>> {
            Ok(self.0.contains(&platform))
        }
    }

    fn client(enabled: bool, platforms: Vec<Platform>) -> PusherClient {
        let config = PusherConfig {
            url: "http://localhost:1".to_string(),
            topic: "com.gemwallet.ios".to_string(),
            enabled,
        };
        PusherClient::new(config, Arc::new(EnabledPlatforms(platforms)))
    }

    fn notification(platform: Platform) -> GorushNotification {
        GorushNotification::for_token_validation("token".to_string(), platform.as_i32())
    }

    #[test]
    fn test_get_topic() {
        let client = client(true, Platform::all());

        assert_eq!(client.get_topic(1), Some("com.gemwallet.ios".to_string()));
        assert_eq!(client.get_topic(2), None);
    }

    #[tokio::test]
    async fn test_push_notifications_disabled() {
        let result = client(false, Platform::all()).push_notifications(vec![notification(Platform::IOS)]).await.unwrap();

        assert_eq!(result.response.counts, 0);
        assert!(result.notifications.is_empty());
    }

    #[tokio::test]
    async fn test_push_notifications_disabled_platform() {
        let client = client(true, vec![Platform::Android]);
        let result = client.push_notifications(vec![notification(Platform::IOS)]).await.unwrap();

        assert_eq!(result.response.counts, 0);
        assert!(result.notifications.is_empty());
        assert!(client.push_notifications(vec![notification(Platform::IOS), notification(Platform::Android)]).await.is_err());
    }
}
