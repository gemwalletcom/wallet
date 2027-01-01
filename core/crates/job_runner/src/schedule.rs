use std::time::SystemTime;

use async_trait::async_trait;

use crate::JobError;

#[derive(Debug, Clone)]
pub struct JobContext {
    pub last_success_at: Option<u64>,
}

#[async_trait]
pub trait JobSchedule: Send + Sync {
    async fn last_success_at(&self, job_name: &str) -> Result<Option<u64>, JobError>;
    async fn mark_success(&self, job_name: &str, timestamp: SystemTime) -> Result<(), JobError>;
}
