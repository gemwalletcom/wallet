use gem_retry::Retry;
use job_runner::{JobPlan, JobSchedule, JobStatusReporter, ShutdownReceiver};
use std::sync::Arc;

#[derive(Clone)]
pub struct WorkerRuntime {
    retry: Retry,
    reporter: Arc<dyn JobStatusReporter>,
    schedule: Arc<dyn JobSchedule>,
}

impl WorkerRuntime {
    pub fn new(retry: Retry, reporter: Arc<dyn JobStatusReporter>, schedule: Arc<dyn JobSchedule>) -> Self {
        Self { retry, reporter, schedule }
    }

    pub fn plan(&self, shutdown: ShutdownReceiver) -> JobPlan {
        JobPlan::new(self.retry.clone(), self.reporter.clone(), shutdown, self.schedule.clone())
    }
}
