use std::error::Error;
use std::sync::Arc;

use services::Services;
use settings::Settings;
use streamer::{ConsumerStatusReporter, QueueName, ShutdownReceiver, SupportWebhookPayload};

use crate::consumers::run_queue;

pub async fn run_consumer_support(settings: Settings, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings))?;
    let consumer = services.support_webhook_consumer(shutdown.clone()).await?;
    run_queue::<SupportWebhookPayload, _, bool>(&services, QueueName::SupportWebhooks, consumer, shutdown, reporter).await
}
