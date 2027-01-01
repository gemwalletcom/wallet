use std::fmt::Debug;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use gem_retry::{Backoff, Retry};
use gem_tracing::{DurationMs, error_with_fields, info_with_fields};
pub mod schedule;
#[cfg(any(test, debug_assertions))]
pub mod testkit;
pub use schedule::{JobContext, JobSchedule};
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

fn time_until_due(last_success_at: Option<u64>, interval: Duration, now: SystemTime) -> Duration {
    match last_success_at {
        Some(timestamp) => interval.saturating_sub(now.duration_since(UNIX_EPOCH + Duration::from_secs(timestamp)).unwrap_or_default()),
        None => Duration::ZERO,
    }
}

pub async fn run_job<Name, F, Fut, R>(name: Name, interval: Duration, retry: Retry, reporter: Arc<dyn JobStatusReporter>, shutdown: ShutdownReceiver, schedule: Arc<dyn JobSchedule>, job_fn: F)
where
    Name: Into<String> + Send + 'static,
    F: Fn(JobContext) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = Result<R, JobError>> + Send + 'static,
    R: Debug + Send + Sync + 'static,
{
    let job_name = name.into();
    let retry = Retry::new(retry.delay.min(interval), retry.timeout.min(interval));
    let mut backoff = Backoff::new(retry.clone());

    loop {
        if *shutdown.borrow() {
            break;
        }

        let last_success_at = match schedule.last_success_at(&job_name).await {
            Ok(last_success_at) => last_success_at,
            Err(error) => {
                error_with_fields!("job schedule read failed", &*error, job = job_name.as_str());
                if sleep_or_shutdown(backoff.failed(Duration::ZERO), &shutdown).await {
                    break;
                }
                continue;
            }
        };
        reporter.restore(&job_name, interval, last_success_at).await;

        let wait = time_until_due(last_success_at, interval, SystemTime::now());
        if wait > Duration::ZERO {
            info_with_fields!("job wait", job = job_name.as_str(), wait = DurationMs(wait));
            if sleep_or_shutdown(wait, &shutdown).await {
                break;
            }
            continue;
        }

        let now = Instant::now();
        info_with_fields!("job start", job = job_name.as_str(), interval = DurationMs(interval));

        let result = job_fn(JobContext { last_success_at }).await;
        let duration = now.elapsed();

        let delay = match result {
            Ok(value) => {
                info_with_fields!("job complete", job = job_name.as_str(), duration = DurationMs(duration), result = format!("{:?}", value));
                if let Err(error) = schedule.mark_success(job_name.as_str(), SystemTime::now()).await {
                    error_with_fields!("job schedule update failed", &*error, job = job_name.as_str());
                }
                reporter.report(&job_name, interval, duration, true).await;
                backoff = Backoff::new(retry.clone());
                interval
            }
            Err(error) => {
                error_with_fields!("job failed", &*error, job = job_name.as_str(), duration = DurationMs(duration));
                reporter.report(&job_name, interval, duration, false).await;
                backoff.failed(Duration::ZERO)
            }
        };

        if *shutdown.borrow() || sleep_or_shutdown(delay, &shutdown).await {
            break;
        }
    }
}

pub struct JobPlan {
    retry: Retry,
    reporter: Arc<dyn JobStatusReporter>,
    shutdown: ShutdownReceiver,
    schedule: Arc<dyn JobSchedule>,
    handles: Vec<JobHandle>,
}

impl JobPlan {
    pub fn new(retry: Retry, reporter: Arc<dyn JobStatusReporter>, shutdown: ShutdownReceiver, schedule: Arc<dyn JobSchedule>) -> Self {
        Self {
            retry,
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
        let retry = self.retry.clone();
        let reporter = self.reporter.clone();
        let shutdown = self.shutdown.clone();
        let schedule = self.schedule.clone();
        let job_name_for_handle = job_name.clone();
        let handle = tokio::spawn(async move {
            run_job(job_name_for_handle, interval, retry, reporter, shutdown, schedule, job_fn).await;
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
    use super::*;
    use crate::testkit::{MemoryJobReporter, MemoryJobSchedule};
    use gem_tracing::human_duration;
    use std::sync::Mutex;

    #[tokio::test(start_paused = true)]
    async fn test_run_job() {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs();
        let half_day = Duration::from_secs(43_200);
        let minute = Duration::from_secs(60);

        for (schedule, interval, failures, runs, restored) in [
            (MemoryJobSchedule::mock(None, 0), half_day, 0, vec![0], None),
            (MemoryJobSchedule::mock(None, 1), half_day, 2, vec![60, 180, 420], None),
            (MemoryJobSchedule::mock(Some(now), 3), half_day, 0, vec![], Some(now)),
            (MemoryJobSchedule::mock(Some(now - 43_200), 0), half_day, 0, vec![0], Some(now - 43_200)),
            (MemoryJobSchedule::mock(None, 0), minute / 4, 3, vec![0, 15, 30, 45], None),
        ] {
            let schedule = Arc::new(schedule);
            let reporter = Arc::new(MemoryJobReporter::default());
            let started = Instant::now();
            let attempts = Arc::new(Mutex::new(Vec::new()));
            let (stop, shutdown) = watch::channel(false);
            let job = {
                let attempts = attempts.clone();
                move |_: JobContext| {
                    let mut attempts = attempts.lock().unwrap();
                    attempts.push(started.elapsed().as_secs());
                    let result = if attempts.len() > failures { Ok(()) } else { Err(JobError::from("busy")) };
                    async move { result }
                }
            };

            tokio::join!(run_job("job", interval, Retry::new(minute, half_day), reporter.clone(), shutdown, schedule, job), async {
                tokio::time::sleep(interval * 5).await;
                stop.send(true).unwrap();
            });

            assert_eq!(*attempts.lock().unwrap(), runs);
            assert_eq!(reporter.restored.lock().unwrap().first(), Some(&restored));
        }
    }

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
