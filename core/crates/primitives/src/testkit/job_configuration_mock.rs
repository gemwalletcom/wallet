use std::time::Duration;

use crate::JobConfiguration;

impl JobConfiguration {
    pub fn mock() -> Self {
        Self {
            initial_interval: Duration::from_millis(1),
            max_interval: Duration::from_millis(1),
            step_factor: 1.0,
        }
    }
}
