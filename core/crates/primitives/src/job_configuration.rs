use std::time::Duration;

use crate::Chain;

const SWAP_IN_TRANSIT_STEP_FACTOR: f64 = 1.5;
const MAX_INTERVAL_AGE_DIVISOR: u32 = 100;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JobConfiguration {
    pub initial_interval: Duration,
    pub max_interval: Duration,
    pub step_factor: f64,
}

impl Default for JobConfiguration {
    fn default() -> Self {
        Self {
            initial_interval: Duration::from_secs(5),
            max_interval: Duration::from_secs(60),
            step_factor: 1.1,
        }
    }
}

impl JobConfiguration {
    pub fn swap_in_transit() -> Self {
        Self {
            step_factor: SWAP_IN_TRANSIT_STEP_FACTOR,
            ..Self::default()
        }
    }

    pub fn transaction_state(chain: Chain) -> Self {
        let config = Self::default();
        Self {
            initial_interval: Duration::from_millis(u64::from(chain.block_time())).clamp(Duration::from_millis(1), config.initial_interval),
            ..config
        }
    }

    pub fn next_interval(&self, current: Duration) -> Duration {
        let max_interval = self.max_interval.max(self.initial_interval);
        let next_interval = Duration::from_millis((current.as_millis() as f64 * self.step_factor) as u64);
        next_interval.clamp(self.initial_interval, max_interval)
    }

    pub fn with_block_time(self, chain: Chain) -> Self {
        let block_time = Duration::from_millis(u64::from(chain.block_time()));
        let max_interval = self.max_interval.max(self.initial_interval);
        Self {
            initial_interval: block_time.clamp(self.initial_interval, max_interval),
            max_interval: max_interval.max(block_time / 2),
            ..self
        }
    }

    pub fn next_check_interval(&self, elapsed: Duration) -> Duration {
        let max_interval = self.max_interval.max(self.initial_interval).max(elapsed / MAX_INTERVAL_AGE_DIVISOR);
        let interval = Duration::from_millis((elapsed.as_millis() as f64 * (self.step_factor - 1.0)) as u64);
        interval.clamp(self.initial_interval, max_interval)
    }

    pub fn max_interval_steps(&self) -> u32 {
        self.max_interval.max(self.initial_interval).as_millis().div_ceil(self.initial_interval.as_millis().max(1)) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_with_block_time() {
        let config = JobConfiguration {
            initial_interval: Duration::from_secs(1),
            max_interval: Duration::from_secs(30),
            step_factor: 2.5,
        };

        assert_eq!(config.with_block_time(Chain::Solana).initial_interval, Duration::from_secs(1));
        assert_eq!(config.with_block_time(Chain::Ethereum).initial_interval, Duration::from_millis(u64::from(Chain::Ethereum.block_time())));
        assert_eq!(config.with_block_time(Chain::Bitcoin).initial_interval, Duration::from_secs(30));
        assert_eq!(config.with_block_time(Chain::Bitcoin).max_interval, Duration::from_secs(300));
        assert_eq!(config.with_block_time(Chain::Bitcoin).step_factor, 2.5);
        assert_eq!(config.with_block_time(Chain::Solana).max_interval, Duration::from_secs(30));
    }

    #[test]
    fn test_next_check_interval() {
        let config = JobConfiguration {
            initial_interval: Duration::from_secs(2),
            max_interval: Duration::from_secs(30),
            step_factor: 2.5,
        };

        assert_eq!(config.next_check_interval(Duration::ZERO), Duration::from_millis(2_000));
        assert_eq!(config.next_check_interval(Duration::from_secs(2)), Duration::from_millis(3_000));
        assert_eq!(config.next_check_interval(Duration::from_secs(5)), Duration::from_millis(7_500));
        assert_eq!(config.next_check_interval(Duration::from_millis(12_500)), Duration::from_millis(18_750));
        assert_eq!(config.next_check_interval(Duration::from_secs(3_000)), Duration::from_millis(30_000));
        assert_eq!(config.next_check_interval(Duration::from_secs(86_400)), Duration::from_secs(864));
    }

    #[test]
    fn test_transaction_state_configuration() {
        assert_eq!(
            JobConfiguration::default(),
            JobConfiguration {
                initial_interval: Duration::from_secs(5),
                max_interval: Duration::from_secs(60),
                step_factor: 1.1,
            }
        );

        let config = JobConfiguration::transaction_state(Chain::Ethereum);

        assert_eq!(config.initial_interval, Duration::from_secs(5));
        assert_eq!(config.max_interval, Duration::from_secs(60));
        assert_eq!(config.step_factor, 1.1);
    }

    #[test]
    fn test_next_interval() {
        let mobile = JobConfiguration {
            initial_interval: Duration::from_secs(5),
            max_interval: Duration::from_secs(30),
            step_factor: 1.5,
        };
        assert_eq!(mobile.next_interval(Duration::from_millis(5_000)), Duration::from_millis(7_500));
        assert_eq!(mobile.next_interval(Duration::from_millis(7_000)), Duration::from_millis(10_500));
        assert_eq!(mobile.next_interval(Duration::from_millis(1_000)), Duration::from_millis(5_000));
        assert_eq!(mobile.next_interval(Duration::from_millis(25_000)), Duration::from_millis(30_000));

        let backend = JobConfiguration {
            initial_interval: Duration::from_secs(60),
            max_interval: Duration::from_secs(300),
            step_factor: 2.0,
        };
        assert_eq!(backend.next_interval(Duration::from_secs(60)), Duration::from_secs(120));
        assert_eq!(backend.next_interval(Duration::from_secs(240)), Duration::from_secs(300));
        assert_eq!(backend.next_interval(Duration::from_secs(300)), Duration::from_secs(300));
        assert_eq!(backend.max_interval_steps(), 5);
    }
}
