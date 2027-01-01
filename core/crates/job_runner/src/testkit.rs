use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;

use crate::{JobError, JobSchedule, JobStatusReporter};

pub struct MemoryJobSchedule {
    last_success_at: Mutex<Option<u64>>,
    failed_reads: AtomicUsize,
}

impl MemoryJobSchedule {
    pub fn mock(last_success_at: Option<u64>, failed_reads: usize) -> Self {
        Self {
            last_success_at: Mutex::new(last_success_at),
            failed_reads: AtomicUsize::new(failed_reads),
        }
    }
}

#[async_trait]
impl JobSchedule for MemoryJobSchedule {
    async fn last_success_at(&self, _job_name: &str) -> Result<Option<u64>, JobError> {
        match self.failed_reads.try_update(Ordering::Relaxed, Ordering::Relaxed, |reads| reads.checked_sub(1)) {
            Ok(_) => Err("loading".into()),
            Err(_) => Ok(*self.last_success_at.lock().unwrap_or_else(PoisonError::into_inner)),
        }
    }

    async fn mark_success(&self, _job_name: &str, timestamp: SystemTime) -> Result<(), JobError> {
        *self.last_success_at.lock().unwrap_or_else(PoisonError::into_inner) = Some(timestamp.duration_since(UNIX_EPOCH)?.as_secs());
        Ok(())
    }
}

#[derive(Default)]
pub struct MemoryJobReporter {
    pub restored: Mutex<Vec<Option<u64>>>,
}

#[async_trait]
impl JobStatusReporter for MemoryJobReporter {
    async fn restore(&self, _name: &str, _interval: Duration, last_success_at: Option<u64>) {
        self.restored.lock().unwrap_or_else(PoisonError::into_inner).push(last_success_at);
    }

    async fn report(&self, _name: &str, _interval: Duration, _duration: Duration, _success: bool) {}
}
