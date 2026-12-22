use std::time::Duration;

use tokio::sync::Mutex;
use tokio::time::{Instant, sleep};

use crate::config::RateConfig;

pub(crate) struct Throttle {
    interval: Duration,
    next: Mutex<Instant>,
}

impl Throttle {
    pub(crate) fn new(rate: RateConfig) -> Self {
        Self {
            interval: rate.period / rate.requests.get(),
            next: Mutex::new(Instant::now()),
        }
    }

    pub(crate) async fn wait(&self) -> Duration {
        let mut next = self.next.lock().await;
        let wait = next.saturating_duration_since(Instant::now());
        sleep(wait).await;
        *next = Instant::now() + self.interval;
        wait
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn test_throttle_pacing() {
        let throttle = Throttle::new(RateConfig {
            requests: NonZeroU32::new(5).unwrap(),
            period: Duration::from_secs(1),
        });
        assert_eq!(throttle.wait().await, Duration::ZERO);
        assert_eq!(throttle.wait().await, Duration::from_millis(200));
        assert_eq!(throttle.wait().await, Duration::from_millis(200));
    }
}
