use std::fmt::Debug;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use async_trait::async_trait;
use gem_tracing::{DurationMs, error_with_fields, info_with_fields};
pub mod schedule;
pub use schedule::{JobContext, JobSchedule, RunDecision};
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{Duration, Instant};

pub type ShutdownReceiver = watch::Receiver<bool>;
pub type JobError = Box<dyn std::error::Error + Send + Sync>;

#[async_trait]
pub trait JobStatusReporter: Send + Sync {
    async fn restore(&self, name: &str, interval: Duration, last_success_at: Option<u64>);
    async fn report(&self, name: &str, interval: Duration, duration: Duration, success: bool);
}

pub async fn sleep_or_shutdown(duration: Duration, shutdown: &ShutdownReceiver) -> bool {
    let mut receiver = shutdown.clone();
    tokio::select! {
        _ = tokio::time::sleep(duration) => false,
        _ = receiver.changed() => true,
    }
}

pub async fn run_job<Name, F, Fut, R>(name: Name, interval: Duration, reporter: Arc<dyn JobStatusReporter>, shutdown: ShutdownReceiver, schedule: Arc<dyn JobSchedule>, job_fn: F)
where
    Name: Into<String> + Send + 'static,
    F: Fn(JobContext) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<R, JobError>> + Send + 'static,
    R: Debug + Send + Sync + 'static,
{
    let job_name = name.into();
    reporter.restore(&job_name, interval, schedule.last_success_at(&job_name).await).await;

    loop {
        if *shutdown.borrow() {
            break;
        }

        let decision = schedule.evaluate(job_name.as_str(), interval, SystemTime::now()).await;
        let context = match decision {
            Ok(RunDecision::Run(context)) => context,
            Ok(RunDecision::Wait(wait)) if wait > Duration::ZERO => {
                info_with_fields!("job wait", job = job_name.as_str(), wait = DurationMs(wait));
                if sleep_or_shutdown(wait, &shutdown).await {
                    break;
                }
                continue;
            }
            Ok(RunDecision::Wait(_)) => continue,
            Err(error) => {
                error_with_fields!("job schedule evaluation failed", &*error, job = job_name.as_str());
                continue;
            }
        };

        let now = Instant::now();
        info_with_fields!("job start", job = job_name.as_str(), interval = DurationMs(interval));

        let result = job_fn(context).await;
        let duration = now.elapsed();

        match result {
            Ok(value) => {
                info_with_fields!("job complete", job = job_name.as_str(), duration = DurationMs(duration), result = format!("{:?}", value));
                if let Err(error) = schedule.mark_success(job_name.as_str(), SystemTime::now()).await {
                    error_with_fields!("job schedule update failed", &*error, job = job_name.as_str());
                }
                reporter.report(&job_name, interval, duration, true).await;
            }
            Err(error) => {
                error_with_fields!("job failed", &*error, job = job_name.as_str(), duration = DurationMs(duration));
                reporter.report(&job_name, interval, duration, false).await;
            }
        }

        if *shutdown.borrow() || sleep_or_shutdown(interval, &shutdown).await {
            break;
        }
    }
}

pub struct JobPlan {
    reporter: Arc<dyn JobStatusReporter>,
    shutdown: ShutdownReceiver,
    schedule: Arc<dyn JobSchedule>,
    handles: Vec<JobHandle>,
}

impl JobPlan {
    pub fn new(reporter: Arc<dyn JobStatusReporter>, shutdown: ShutdownReceiver, schedule: Arc<dyn JobSchedule>) -> Self {
        Self {
            reporter,
            shutdown,
            schedule,
            handles: Vec::new(),
        }
    }

    pub fn job<Name, F, Fut, R>(mut self, name: Name, interval: Duration, job_fn: F) -> Self
    where
        Name: Into<String> + Send + 'static,
        F: Fn(JobContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = Result<R, JobError>> + Send + 'static,
        R: Debug + Send + Sync + 'static,
    {
        let job_name = name.into();
        let finished = Arc::new(AtomicBool::new(false));
        let finished_clone = finished.clone();
        let reporter = self.reporter.clone();
        let shutdown = self.shutdown.clone();
        let schedule = self.schedule.clone();
        let job_name_for_handle = job_name.clone();
        let handle = tokio::spawn(async move {
            run_job(job_name_for_handle, interval, reporter, shutdown, schedule, job_fn).await;
            finished_clone.store(true, Ordering::Relaxed);
        });
        self.handles.push(JobHandle::new(job_name, handle, finished));
        self
    }

    pub fn finish(self) -> Vec<JobHandle> {
        self.handles
    }
}

pub struct JobHandle {
    name: String,
    handle: JoinHandle<()>,
    finished: Arc<AtomicBool>,
}

impl JobHandle {
    pub fn new(name: String, handle: JoinHandle<()>, finished: Arc<AtomicBool>) -> Self {
        Self { name, handle, finished }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn status_flag(&self) -> Arc<AtomicBool> {
        self.finished.clone()
    }

    pub fn into_handle(self) -> JoinHandle<()> {
        self.handle
    }
}

#[cfg(test)]
mod tests {
    use gem_tracing::human_duration;
    use std::time::Duration;

    #[test]
    fn duration_zero() {
        assert_eq!(human_duration(Duration::ZERO), "0s");
    }

    #[test]
    fn duration_sub_second() {
        assert_eq!(human_duration(Duration::from_millis(250)), "250ms");
    }

    #[test]
    fn duration_seconds_and_minutes() {
        assert_eq!(human_duration(Duration::from_secs(12)), "12s");
        assert_eq!(human_duration(Duration::from_secs(90)), "1m 30s");
        assert_eq!(human_duration(Duration::from_secs(65)), "1m 5s");
    }

    #[test]
    fn duration_hours_and_days() {
        assert_eq!(human_duration(Duration::from_secs(3_600 * 5 + 42)), "5h 42s");
        assert_eq!(human_duration(Duration::from_secs(86_400 + 3_600 * 2)), "1d 2h");
        assert_eq!(human_duration(Duration::from_secs(90_000)), "1d 1h");
    }
}
