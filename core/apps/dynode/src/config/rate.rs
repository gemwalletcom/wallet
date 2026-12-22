use std::num::NonZeroU32;
use std::time::Duration;

use serde::Deserialize;
use serde_serializers::duration;

#[derive(Clone, Copy, Debug, Deserialize)]
pub struct RateConfig {
    pub requests: NonZeroU32,
    #[serde(deserialize_with = "duration::deserialize")]
    pub period: Duration,
}
