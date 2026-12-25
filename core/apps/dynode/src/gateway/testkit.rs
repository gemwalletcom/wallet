use std::collections::HashMap;

use reqwest::Client;

use super::endpoint::Endpoint;
use super::route::Route;
use super::service::Gateway;
use crate::cache::RequestCache;
use crate::config::RoutesConfig;
use crate::config::routes::{EndpointConfig, RouteConfig};
use crate::metrics::Metrics;

impl Route {
    pub(super) fn mock(group: &str, service: &str) -> Self {
        Self::mock_groups(&[group], service)
    }

    pub(super) fn mock_groups(groups: &[&str], service: &str) -> Self {
        let config = RouteConfig {
            groups: groups.iter().map(|group| group.to_string()).collect(),
            ..RouteConfig::mock()
        };
        Self::new(service.to_string(), config, &[429, 503], &[], &Client::new(), &HashMap::new()).unwrap()
    }
}

impl Endpoint {
    pub(super) fn mock(url: &str) -> Self {
        let config = EndpointConfig {
            url: url.to_string(),
            ..EndpointConfig::mock()
        };
        Self::new(config, None, &Client::new(), &HashMap::new()).unwrap()
    }
}

impl Gateway {
    pub(super) fn mock() -> Self {
        Self::mock_with_endpoints(
            ["key_1", "key_2"]
                .map(|name| EndpointConfig {
                    name: name.to_string(),
                    ..EndpointConfig::mock()
                })
                .into(),
        )
    }

    pub(super) fn mock_with_endpoints(endpoints: Vec<EndpointConfig>) -> Self {
        let config = RoutesConfig {
            routes: HashMap::from([("indexer_blockscout".to_string(), RouteConfig { endpoints, ..RouteConfig::mock() })]),
            ..RoutesConfig::mock()
        };
        Self::new(config, Metrics::mock(), RequestCache::default()).unwrap()
    }
}
