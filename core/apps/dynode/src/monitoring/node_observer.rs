use std::{
    str::FromStr,
    time::{Duration, Instant},
};

use chain_providers::{ProviderConfig, ProviderFactory};
use primitives::{Chain, NodeStatusState};
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};

use super::observation::NodeStatusObservation;
use super::switch_reason::NodeMonitorError;
use super::telemetry::NodeTelemetry;
use crate::config::Url;

pub(super) async fn observe_node(chain: Chain, url: Url) -> NodeStatusObservation {
    NodeTelemetry::log_check_started(chain, &url);
    let observation = |state, latency| NodeStatusObservation::new(url.clone(), state, latency);

    let headers = match request_headers(&url) {
        Ok(headers) => headers,
        Err(error) => return observation(NodeStatusState::error(error), Duration::ZERO).with_monitor_error(NodeMonitorError::Request),
    };
    let client = match gem_reqwest::builder().default_headers(headers).build() {
        Ok(client) => client,
        Err(error) => return observation(NodeStatusState::error(error.to_string()), Duration::ZERO).with_monitor_error(NodeMonitorError::Request),
    };
    let provider = ProviderFactory::new_provider_with_client(ProviderConfig::new(chain, &url.url), client);

    let started_at = Instant::now();
    let status = provider.get_node_status().await;
    let latency = started_at.elapsed();
    match status {
        Ok(status) => observation(NodeStatusState::healthy(status), latency),
        Err(error) => observation(NodeStatusState::error(error.to_string()), latency).with_monitor_error(NodeMonitorError::from_error(error.as_ref())),
    }
}

fn request_headers(url: &Url) -> Result<HeaderMap, String> {
    match &url.headers {
        Some(headers) => headers
            .iter()
            .map(|(name, value)| Ok((HeaderName::from_str(name).map_err(|error| error.to_string())?, HeaderValue::from_str(value).map_err(|error| error.to_string())?)))
            .collect(),
        None => Ok(HeaderMap::new()),
    }
}
