use std::error::Error;
use std::sync::Arc;

use cacher::CacherClient;
use streamer::ShutdownReceiver;

use super::repository::{PostgresRepository, Repository};
use super::{ChatwootClient, SupportApiClient, SupportClient, SupportWebhookConsumer};
use crate::Services;

impl Services {
    pub async fn support(&self, shutdown: ShutdownReceiver) -> Result<SupportClient, Box<dyn Error + Send + Sync>> {
        let stream_producer = self.stream_producer("daemon_support_producer", shutdown).await?;
        Ok(SupportClient::new(self.support_repository(), Arc::new(stream_producer), self.cacher().await?))
    }

    pub fn support_api(&self, cacher: CacherClient) -> SupportApiClient {
        let support = &self.settings.support;
        SupportApiClient::new(
            ChatwootClient::new(support.url.clone(), support.widget.ios.clone(), support.identity.ios.clone()),
            ChatwootClient::new(support.url.clone(), support.widget.android.clone(), support.identity.android.clone()),
            self.support_repository(),
            self.config(),
            Arc::new(cacher),
        )
    }

    pub(crate) fn support_repository(&self) -> Arc<dyn Repository> {
        Arc::new(PostgresRepository::new(self.database()))
    }

    pub async fn support_webhook_consumer(&self, shutdown: ShutdownReceiver) -> Result<SupportWebhookConsumer, Box<dyn Error + Send + Sync>> {
        Ok(SupportWebhookConsumer::new(self.support(shutdown).await?))
    }
}
