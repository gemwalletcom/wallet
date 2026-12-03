use std::time::Duration;

use chain_traits::node_check::NodeCheckProfile;
use serde::Deserialize;
use serde_serializers::duration;

#[derive(Debug, Deserialize, Clone)]
pub struct MonitoringConfig {
    pub enabled: bool,
    #[serde(default)]
    pub profile: NodeCheckProfile,
    #[serde(deserialize_with = "duration::deserialize")]
    pub interval: Duration,
    #[serde(default, deserialize_with = "duration::deserialize_option")]
    pub latency: Option<Duration>,
    pub trigger: FailureTriggerConfig,
}

#[derive(Debug, Default, Deserialize, Clone)]
pub struct ChainMonitoringConfig {
    #[serde(default, deserialize_with = "duration::deserialize_option")]
    pub interval: Option<Duration>,
    #[serde(default, deserialize_with = "duration::deserialize_option")]
    pub latency: Option<Duration>,
}

#[derive(Debug, Deserialize, Clone)]
pub struct FailureTriggerConfig {
    pub failures: usize,
    pub rate: u8,
    #[serde(deserialize_with = "duration::deserialize")]
    pub window: Duration,
}
