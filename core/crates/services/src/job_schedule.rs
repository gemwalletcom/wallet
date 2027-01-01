use std::error::Error;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use cacher::CacherClient;
use job_runner::{JobError, JobSchedule};

use crate::Services;

struct CacherJobTracker {
    statuses: CacherClient,
    service: String,
}

impl CacherJobTracker {
    fn new(statuses: CacherClient, service: &str) -> Self {
        Self { statuses, service: service.to_string() }
    }

    fn job_key(&self, job_name: &str) -> String {
        format!("{}:{}", self.service, job_name)
    }
}

#[async_trait]
impl JobSchedule for CacherJobTracker {
    async fn last_success_at(&self, job_name: &str) -> Result<Option<u64>, JobError> {
        self.statuses.last_success(&self.job_key(job_name)).await
    }

    async fn mark_success(&self, job_name: &str, timestamp: SystemTime) -> Result<(), JobError> {
        let seconds = timestamp.duration_since(UNIX_EPOCH).map_err(|error| Box::new(error) as JobError)?.as_secs();
        self.statuses.set_last_success(&self.job_key(job_name), seconds).await
    }
}

impl Services {
    pub async fn job_schedule(&self, service: &str) -> Result<Arc<dyn JobSchedule>, Box<dyn Error + Send + Sync>> {
        Ok(Arc::new(CacherJobTracker::new(self.cacher().await?, service)))
    }
}
