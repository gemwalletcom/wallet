use std::error::Error;
use std::sync::Arc;

use services::Services;
use services::notifications::PushMetrics;
use settings::Settings;
use streamer::{ConsumerStatusReporter, InAppNotificationPayload, NotificationsFailedPayload, NotificationsPayload, QueueName, ShutdownReceiver};
use tokio::task::JoinSet;

use crate::consumers::{join_consumers, run_queue};

pub async fn run(settings: Settings, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn PushMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings))?;

    let mut consumers = JoinSet::new();
    consumers.spawn(run_notification_consumer(services.clone(), QueueName::NotificationsPriceAlerts, shutdown.clone(), reporter.clone(), metrics.clone()));
    consumers.spawn(run_notification_consumer(services.clone(), QueueName::NotificationsTransactions, shutdown.clone(), reporter.clone(), metrics.clone()));
    consumers.spawn(run_notification_consumer(services.clone(), QueueName::NotificationsObservers, shutdown.clone(), reporter.clone(), metrics.clone()));
    consumers.spawn(run_notification_consumer(services.clone(), QueueName::NotificationsSupport, shutdown.clone(), reporter.clone(), metrics.clone()));
    consumers.spawn(run_notification_consumer(services.clone(), QueueName::NotificationsRewards, shutdown.clone(), reporter.clone(), metrics.clone()));
    consumers.spawn(run_notification_consumer(services.clone(), QueueName::NotificationsFiatPurchase, shutdown.clone(), reporter.clone(), metrics.clone()));
    consumers.spawn(run_notifications_failed_consumer(services.clone(), QueueName::NotificationsFailed, shutdown.clone(), reporter.clone()));
    consumers.spawn(run_in_app_notifications_consumer(services.clone(), shutdown.clone(), reporter.clone()));
    join_consumers(consumers).await
}

async fn run_notification_consumer(services: Services, queue: QueueName, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>, metrics: Arc<dyn PushMetrics>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.notifications_consumer(&queue.to_string(), shutdown.clone(), metrics).await?;
    run_queue::<NotificationsPayload, _, usize>(&services, queue, consumer, shutdown, reporter).await
}

async fn run_notifications_failed_consumer(services: Services, queue: QueueName, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let consumer = services.notifications_failed_consumer();
    run_queue::<NotificationsFailedPayload, _, usize>(&services, queue, consumer, shutdown, reporter).await
}

async fn run_in_app_notifications_consumer(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let queue = QueueName::NotificationsInApp;
    let consumer = services.in_app_notifications_consumer(&queue.to_string(), shutdown.clone()).await?;
    run_queue::<InAppNotificationPayload, _, usize>(&services, queue, consumer, shutdown, reporter).await
}
