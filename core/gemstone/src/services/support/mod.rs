pub mod model;
pub mod rules;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use crate::models::state::GemLoadState;
use crate::services::error::GemServiceError;
use std::collections::HashSet;
use std::future::Future;
use std::sync::{Arc, Mutex};

use primitives::{DateTime, SupportAttachment, SupportMessage, SupportMessageInput, SupportMessageStatus, SupportTyping};

use crate::alien::AlienProvider;
use crate::api::{GemApiError, GemDeviceApiClient};
use crate::services::explorer::GemExplorerService;
use crate::services::file::{GemFileStore, download};
use crate::services::notifications::{GemNotificationsService, GemPushState};

pub use model::{GemSupportAttachment, GemSupportAttachmentRow, GemSupportChatGroup, GemSupportMessageOutcome, GemSupportMessageRow};
pub use store::GemSupportStore;

#[derive(uniffi::Object)]
pub struct GemSupportService {
    api: Arc<GemDeviceApiClient>,
    store: Arc<dyn GemSupportStore>,
    files: Arc<dyn GemFileStore>,
    provider: Arc<dyn AlienProvider>,
    notifications: Arc<GemNotificationsService>,
    explorer: Arc<GemExplorerService>,
    sending: Mutex<HashSet<String>>,
}

#[uniffi::export]
impl GemSupportService {
    #[uniffi::constructor]
    pub fn new(api: Arc<GemDeviceApiClient>, store: Arc<dyn GemSupportStore>, files: Arc<dyn GemFileStore>, provider: Arc<dyn AlienProvider>, notifications: Arc<GemNotificationsService>, explorer: Arc<GemExplorerService>) -> Self {
        Self {
            api,
            store,
            files,
            provider,
            notifications,
            explorer,
            sending: Mutex::new(HashSet::new()),
        }
    }

    pub async fn enable_notifications(&self) -> Option<GemPushState> {
        self.notifications.ask_to_enable().await
    }

    pub async fn image_file(&self, url: String) -> Result<String, GemServiceError> {
        let file_name = rules::image_file_name(&url);
        if self.files.exists(file_name.clone()) {
            return Ok(self.files.path(file_name));
        }
        let image = download(&self.provider, url).await?;
        self.files.save_named_file(image, file_name)
    }

    pub async fn refresh(&self, messages: Vec<SupportMessage>) -> GemLoadState {
        GemLoadState::of(&self.sync_messages(rules::sync_from_timestamp(messages)).await)
    }

    pub async fn send_text(&self, content: String, attachment: Option<SupportAttachment>) -> Result<(), GemServiceError> {
        let content = match attachment {
            Some(SupportAttachment::Transaction(item)) => rules::transaction_message(&content, item.transaction.asset_id.chain, &self.explorer.transaction_link(&item.transaction).link),
            None => content,
        };
        let message = rules::pending_message(gem_uuid::v4(), content.clone(), vec![], DateTime::now());
        self.deliver(message, self.api.client.send_support_message(SupportMessageInput { content })).await
    }

    pub async fn send_image(&self, image: Vec<u8>) -> Result<(), GemServiceError> {
        let id = gem_uuid::v4();
        let file_name = format!("image-{id}.jpg");
        let pending_image = rules::pending_image(id.clone(), file_name.clone(), image.len() as u64);
        let message = rules::pending_message(id, String::new(), vec![pending_image], DateTime::now());
        self.deliver(message, self.api.client.send_support_image(image, file_name, "image/jpeg".to_string())).await
    }

    pub async fn retry_message(&self, message: SupportMessage) -> Result<(), GemServiceError> {
        if !rules::can_retry(&message) {
            return Err(GemServiceError::Unsupported {
                msg: "only a text message the user sent can be retried".to_string(),
            });
        }
        let content = message.content.clone();
        let message = rules::with_status(message, SupportMessageStatus::Sending);
        self.deliver(message, self.api.client.send_support_message(SupportMessageInput { content })).await
    }
}

impl GemSupportService {
    pub async fn recover_interrupted_messages(&self) -> Result<(), GemServiceError> {
        let sending = self.sending.lock().expect("support sending ids").iter().cloned().collect();
        self.store.fail_pending_messages(sending).await
    }

    pub async fn save_messages(&self, messages: Vec<SupportMessage>) -> Result<(), GemServiceError> {
        self.store.save_messages(messages).await
    }

    pub fn update_typing(&self, typing: SupportTyping) -> Result<(), GemServiceError> {
        self.store.update_typing(typing)
    }

    pub fn clear_typing(&self) -> Result<(), GemServiceError> {
        self.store.clear_typing()
    }

    async fn sync_messages(&self, from_timestamp: u64) -> Result<(), GemServiceError> {
        let messages = self.api.client.get_support_messages(from_timestamp).await.map_err(GemApiError::from)?;
        self.store.save_messages(messages).await
    }

    async fn deliver<F, E>(&self, message: SupportMessage, send: F) -> Result<(), GemServiceError>
    where
        F: Future<Output = Result<SupportMessage, E>>,
        GemApiError: From<E>,
    {
        self.store.save_messages(vec![message.clone()]).await?;
        self.sending.lock().expect("support sending ids").insert(message.id.clone());
        let outcome = send.await;
        self.sending.lock().expect("support sending ids").remove(&message.id);
        match outcome {
            Ok(sent) => self.store.save_message(message.id, sent).await,
            Err(error) => {
                self.store.save_messages(vec![rules::with_status(message, SupportMessageStatus::Failed)]).await?;
                Err(GemApiError::from(error).into())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use primitives::SupportMessageSender;

    use super::testkit::MemorySupportStore;
    use super::*;

    #[test]
    fn test_recovery_fails_what_a_kill_left_sending_and_spares_what_is_still_in_flight() {
        block_on(async {
            let store = Arc::new(MemorySupportStore::default());
            let service = GemSupportService::mock(store.clone());
            store
                .save_messages(vec![
                    rules::pending_message("abandoned".into(), "hi".into(), vec![], DateTime::now()),
                    rules::pending_message("in-flight".into(), "yo".into(), vec![], DateTime::now()),
                ])
                .await
                .unwrap();
            service.sending.lock().unwrap().insert("in-flight".to_string());

            service.recover_interrupted_messages().await.unwrap();

            assert_eq!(store.statuses(), vec![("abandoned".to_string(), SupportMessageStatus::Failed), ("in-flight".to_string(), SupportMessageStatus::Sending),]);
        })
    }

    #[test]
    fn test_a_send_that_failed_is_no_longer_in_flight() {
        block_on(async {
            let store = Arc::new(MemorySupportStore::default());
            let service = GemSupportService::mock(store.clone());

            assert!(service.send_text("hello".to_string(), None).await.is_err(), "the test provider answers 500");

            assert!(service.sending.lock().unwrap().is_empty(), "a finished send leaves nothing to recover");
            assert_eq!(store.statuses().into_iter().map(|(_, status)| status).collect::<Vec<_>>(), vec![SupportMessageStatus::Failed]);
        })
    }

    #[test]
    fn test_a_refresh_syncs_from_the_last_agent_message_shown() {
        block_on(async {
            let provider = Arc::new(crate::testkit::TestAlienProvider::with_json(200, "[]"));
            let service = GemSupportService::mock_with_provider(Arc::new(MemorySupportStore::default()), provider.clone());
            let agent = |id: &str, timestamp: i64| SupportMessage {
                sender: SupportMessageSender::mock_agent("Agent"),
                ..SupportMessage::mock(id, timestamp)
            };

            let state = service.refresh(vec![agent("a", 30), SupportMessage::mock("b", 40)]).await;

            assert_eq!(state, GemLoadState::Data);
            assert_eq!(
                provider.requested_paths(),
                vec!["/v1/devices/support/messages?from_timestamp=30".to_string()],
                "the user's own later message does not move the cursor"
            );
        })
    }
}
