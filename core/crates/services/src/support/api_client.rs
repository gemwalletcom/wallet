use std::error::Error;
use std::future::Future;
use std::sync::Arc;

use cacher::RateLimitCacher;
use config_keys::RateLimitKey;
use primitives::{DateTime, Device, Platform, RequestError, SupportAction, SupportContact, SupportMessage, SupportMessageInput};
use storage::DeviceRecord;

use super::chatwoot::ChatwootClient;
use super::model::ChatwootSession;
use super::repository::Repository;
use crate::ConfigCacher;

pub struct SupportApiClient {
    chatwoot_ios: ChatwootClient,
    chatwoot_android: ChatwootClient,
    repository: Arc<dyn Repository>,
    config: Arc<ConfigCacher>,
    rate_limiter: Arc<dyn RateLimitCacher>,
}

impl SupportApiClient {
    pub(crate) fn new(chatwoot_ios: ChatwootClient, chatwoot_android: ChatwootClient, repository: Arc<dyn Repository>, config: Arc<ConfigCacher>, rate_limiter: Arc<dyn RateLimitCacher>) -> Self {
        Self {
            chatwoot_ios,
            chatwoot_android,
            repository,
            config,
            rate_limiter,
        }
    }

    pub async fn messages(&self, device: &DeviceRecord, since: Option<DateTime>) -> Result<Vec<SupportMessage>, Box<dyn Error + Send + Sync>> {
        let chatwoot = self.chatwoot(device.device.platform);
        self.with_session(device, |session| async move { chatwoot.messages(&session, since).await }).await
    }

    pub async fn send_message(&self, device: &DeviceRecord, input: SupportMessageInput) -> Result<SupportMessage, Box<dyn Error + Send + Sync>> {
        self.consume_message_limit(device).await?;
        let chatwoot = self.chatwoot(device.device.platform);
        self.with_session(device, |session| async move { chatwoot.send_message(&session, input.content).await }).await
    }

    pub async fn send_image(&self, device: &DeviceRecord, data: Vec<u8>, file_name: String, content_type: String) -> Result<SupportMessage, Box<dyn Error + Send + Sync>> {
        self.consume_message_limit(device).await?;
        let chatwoot = self.chatwoot(device.device.platform);
        self.with_session(device, |session| async move { chatwoot.send_image(&session, data, file_name, content_type).await }).await
    }

    pub async fn run_action(&self, device: &DeviceRecord, action: SupportAction) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let chatwoot = self.chatwoot(device.device.platform);
        self.with_session(device, |session| async move {
            match action {
                SupportAction::Typing(status) => chatwoot.set_typing(&session, status).await,
                SupportAction::LastSeen => chatwoot.update_last_seen(&session).await,
            }
        })
        .await
    }

    pub async fn update_contact(&self, device_id: i32, device: &Device, country: Option<String>, contact: Option<SupportContact>) -> Result<(), Box<dyn Error + Send + Sync>> {
        let Some(session) = self.get_session(device_id).await? else {
            return Ok(());
        };
        let chatwoot = self.chatwoot(device.platform);
        let session = match chatwoot.update_contact(&session, device, country.clone(), contact.clone()).await? {
            Some(session) => session,
            None => chatwoot.create_session(device, country, contact).await?,
        };
        self.set_session(device_id, &session).await?;
        Ok(())
    }

    async fn with_session<T, F, Fut>(&self, device: &DeviceRecord, call: F) -> Result<T, Box<dyn Error + Send + Sync>>
    where
        F: FnOnce(ChatwootSession) -> Fut,
        Fut: Future<Output = Result<T, Box<dyn Error + Send + Sync>>>,
    {
        let chatwoot = self.chatwoot(device.device.platform);
        let session = match self.get_session(device.id).await? {
            Some(session) => session,
            None => self.create_session(chatwoot, device).await?,
        };
        call(session).await
    }

    fn chatwoot(&self, platform: Platform) -> &ChatwootClient {
        match platform {
            Platform::IOS => &self.chatwoot_ios,
            Platform::Android => &self.chatwoot_android,
        }
    }

    async fn get_session(&self, device_id: i32) -> Result<Option<ChatwootSession>, Box<dyn Error + Send + Sync>> {
        let auth_token = self.repository.get_session_token(device_id).await?;
        Ok(auth_token.map(|auth_token| ChatwootSession { auth_token }))
    }

    async fn create_session(&self, chatwoot: &ChatwootClient, device: &DeviceRecord) -> Result<ChatwootSession, Box<dyn Error + Send + Sync>> {
        let session = chatwoot.create_session(&device.device, None, None).await?;
        self.set_session(device.id, &session).await?;
        Ok(session)
    }

    async fn set_session(&self, device_id: i32, session: &ChatwootSession) -> Result<(), Box<dyn Error + Send + Sync>> {
        self.repository.set_session_token(device_id, session.auth_token.clone()).await?;
        Ok(())
    }

    async fn consume_message_limit(&self, device: &DeviceRecord) -> Result<(), Box<dyn Error + Send + Sync>> {
        let key = RateLimitKey::SupportMessagePerDeviceLimit;
        match self.rate_limiter.consume(key, &device.id.to_string(), self.config.get_rate_limit(key).await?).await? {
            true => Ok(()),
            false => Err(RequestError::LimitReached.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{MemoryConfigRepository, MemoryRateLimiter, MemorySupportRepository};
    use config_keys::RateLimitWindow;
    use primitives::SupportMessageInput;

    #[tokio::test]
    async fn test_send_message() {
        let config = Arc::new(ConfigCacher::new(Arc::new(MemoryConfigRepository::new())));
        let chatwoot = || ChatwootClient::new("http://127.0.0.1:9".to_string(), "widget".to_string(), "identity".to_string());
        let client = SupportApiClient::new(chatwoot(), chatwoot(), Arc::new(MemorySupportRepository::default()), config.clone(), Arc::new(MemoryRateLimiter::default()));
        let limit = config.get_rate_limit(RateLimitKey::SupportMessagePerDeviceLimit).await.unwrap().get(RateLimitWindow::Minute);
        let device = DeviceRecord::mock();
        let limited = |error: Box<dyn Error + Send + Sync>| matches!(error.downcast_ref::<RequestError>(), Some(RequestError::LimitReached));

        for _ in 0..limit {
            assert!(!limited(client.send_message(&device, SupportMessageInput::mock()).await.unwrap_err()));
        }
        assert!(limited(client.send_message(&device, SupportMessageInput::mock()).await.unwrap_err()));
        assert!(limited(client.send_image(&device, vec![], "image.png".to_string(), "image/png".to_string()).await.unwrap_err()));
        assert!(!limited(client.send_message(&DeviceRecord { id: device.id + 1, ..DeviceRecord::mock() }, SupportMessageInput::mock()).await.unwrap_err()));
    }
}
