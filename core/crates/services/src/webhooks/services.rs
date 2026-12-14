use std::sync::Arc;

use streamer::StreamProducer;
use support::ChatwootWebhookVerifier;

use super::WebhooksClient;
use crate::Services;

impl Services {
    pub fn webhooks(&self, stream_producer: StreamProducer) -> WebhooksClient {
        WebhooksClient::new(Arc::new(stream_producer), ChatwootWebhookVerifier::new(self.settings.support.webhook.key.secret.clone()))
    }
}
