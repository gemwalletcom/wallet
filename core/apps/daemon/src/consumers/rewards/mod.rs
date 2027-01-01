use std::error::Error;
use std::sync::Arc;

use primitives::rewards::RedemptionStatus;
use services::Services;
use settings::Settings;
use streamer::{ConsumerStatusReporter, QueueName, RewardsNotificationPayload, RewardsRedemptionPayload, ShutdownReceiver};
use tokio::task::JoinSet;

use crate::consumers::{join_consumers, run_queue};

pub async fn run_consumer_rewards(settings: Settings, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings))?;

    let mut consumers = JoinSet::new();
    consumers.spawn(run_rewards_events(services.clone(), shutdown.clone(), reporter.clone()));
    consumers.spawn(run_rewards_redemptions(services.clone(), shutdown.clone(), reporter.clone()));
    join_consumers(consumers).await
}

async fn run_rewards_events(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let queue = QueueName::RewardsEvents;
    let consumer = services.rewards_consumer(&queue.to_string(), shutdown.clone()).await?;
    run_queue::<RewardsNotificationPayload, _, usize>(&services, queue, consumer, shutdown, reporter).await
}

async fn run_rewards_redemptions(services: Services, shutdown: ShutdownReceiver, reporter: Arc<dyn ConsumerStatusReporter>) -> Result<(), Box<dyn Error + Send + Sync>> {
    let queue = QueueName::RewardsRedemptions;
    let consumer = services.rewards_redemption_consumer(&queue.to_string(), shutdown.clone()).await?;
    run_queue::<RewardsRedemptionPayload, _, RedemptionStatus>(&services, queue, consumer, shutdown, reporter).await
}
