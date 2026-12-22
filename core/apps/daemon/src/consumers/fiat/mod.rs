use std::error::Error;
use std::sync::Arc;

use services::Services;
use services::fiat::FiatMetrics;
use settings::Settings;
use streamer::{ConsumerStatusReporter, FiatWebhookPayload, QueueName, ShutdownReceiver};

use crate::consumers::run_queue;

pub async fn run_consumer_fiat(settings: Settings, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn FiatMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings))?;
    let queue = QueueName::FiatOrderWebhooks;
    let consumer = services.fiat_webhook_consumer(&queue.to_string(), shutdown.clone(), metrics).await?;
    run_queue::<FiatWebhookPayload, _, bool>(&services, queue, consumer, shutdown, reporter).await
}
