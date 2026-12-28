use std::collections::HashMap;
use std::error::Error;
use std::sync::Arc;

use gem_tracing::{info_with_fields, warn_with_fields};
use primitives::Platform;
use pusher::PushProvider;
use streamer::{NotificationsFailedPayload, NotificationsPayload, StreamProducerQueue, consumer::MessageConsumer};

use super::{PushErrorReason, PushMetrics, PushStatus};

pub struct NotificationsConsumer {
    pub pusher: Arc<dyn PushProvider>,
    pub stream_producer: Arc<dyn StreamProducerQueue>,
    metrics: Arc<dyn PushMetrics>,
}

impl NotificationsConsumer {
    pub fn new(pusher: Arc<dyn PushProvider>, stream_producer: Arc<dyn StreamProducerQueue>, metrics: Arc<dyn PushMetrics>) -> Self {
        Self { pusher, stream_producer, metrics }
    }
}

impl MessageConsumer<NotificationsPayload, usize> for NotificationsConsumer {
    async fn should_consume(&self, _payload: &NotificationsPayload) -> Result<bool, Box<dyn Error + Send + Sync>> {
        Ok(true)
    }

    async fn consume(&self, payload: NotificationsPayload) -> Result<usize, Box<dyn Error + Send + Sync>> {
        let result = self.pusher.push_notifications(payload.notifications).await?;
        let counts = result.response.counts as usize;

        info_with_fields!("gorush response", counts = counts, success = result.response.success.as_str());

        let failures = result.failures();
        let reasons: HashMap<&str, PushErrorReason> = failures.iter().map(|failure| (failure.error.token.as_str(), PushErrorReason::from(&failure.error))).collect();
        for notification in &result.notifications {
            info_with_fields!(
                "send push notification",
                notification_type = notification.data.notification_type.as_ref(),
                chain = notification.chain.as_ref().map_or("", AsRef::as_ref),
                platform = Platform::from_i32(notification.platform).map_or("", Into::into),
                hash = notification.data.transaction_id().map(|id| id.hash).unwrap_or_default(),
                title = notification.title.as_str(),
                message = notification.message.as_str()
            );
            let status = notification.tokens.iter().find_map(|token| reasons.get(token.as_str())).map_or(PushStatus::Success, |reason| PushStatus::Error(*reason));
            self.metrics.record_push(notification, status);
        }

        for failure in &failures {
            warn_with_fields!(
                "push error",
                notification_type = failure.notification.data.notification_type.as_ref(),
                chain = failure.notification.chain.as_ref().map_or("", AsRef::as_ref),
                platform = Platform::from_i32(failure.notification.platform).map_or("", Into::into),
                hash = failure.notification.data.transaction_id().map(|id| id.hash).unwrap_or_default(),
                error = failure.error.error.as_str()
            );
        }

        if !failures.is_empty() {
            self.stream_producer.publish_notifications_failed(NotificationsFailedPayload::new(failures)).await?;
        }

        Ok(counts)
    }
}

#[cfg(test)]
mod tests {
    use primitives::Device;
    use push_notification::{GorushNotification, PushErrorLog, PushNotification, PushNotificationTypes};
    use streamer::QueueName;

    use super::*;
    use crate::testkit::{RecordingPushMetrics, RecordingPushProvider, RecordingStreamProducer};

    fn payload() -> NotificationsPayload {
        let data = PushNotification {
            notification_type: PushNotificationTypes::Test,
            data: None,
        };
        NotificationsPayload::new(GorushNotification::from_device(Device::mock(), "title".to_string(), "message".to_string(), data).into_iter().collect())
    }

    #[tokio::test]
    async fn test_consume_publishes_failed_tokens() {
        let pusher = Arc::new(RecordingPushProvider::new(vec![PushErrorLog {
            token: "test-token-123".to_string(),
            error: "BadDeviceToken".to_string(),
        }]));
        let producer = Arc::new(RecordingStreamProducer::new());
        let metrics = Arc::new(RecordingPushMetrics::default());
        let consumer = NotificationsConsumer::new(pusher.clone(), producer.clone(), metrics.clone());

        assert_eq!(consumer.consume(payload()).await.unwrap(), 1);

        assert_eq!(metrics.pushes(), vec![("test-device-id".to_string(), PushStatus::Error(PushErrorReason::InvalidDevice))]);
        assert_eq!(pusher.pushed().len(), 1);
        let published = producer.published();
        assert_eq!(published.len(), 1);
        assert_eq!(published[0].0, QueueName::NotificationsFailed);
        assert_eq!(published[0].1["failures"][0]["notification"]["device_id"], "test-device-id");
        assert_eq!(published[0].1["failures"][0]["error"]["error"], "BadDeviceToken");
    }

    #[tokio::test]
    async fn test_consume_delivered_publishes_nothing() {
        let producer = Arc::new(RecordingStreamProducer::new());
        let metrics = Arc::new(RecordingPushMetrics::default());
        let consumer = NotificationsConsumer::new(Arc::new(RecordingPushProvider::new(vec![])), producer.clone(), metrics.clone());

        assert_eq!(consumer.consume(payload()).await.unwrap(), 1);
        assert_eq!(metrics.pushes(), vec![("test-device-id".to_string(), PushStatus::Success)]);
        assert!(producer.published().is_empty());
    }

    #[tokio::test]
    async fn test_consume_push_failure() {
        let producer = Arc::new(RecordingStreamProducer::new());
        let metrics = Arc::new(RecordingPushMetrics::default());
        let consumer = NotificationsConsumer::new(Arc::new(RecordingPushProvider::failing("gorush unavailable")), producer.clone(), metrics.clone());

        let error = consumer.consume(payload()).await.unwrap_err();

        assert!(error.to_string().contains("gorush unavailable"));
        assert!(metrics.pushes().is_empty());
        assert!(producer.published().is_empty());
    }
}
