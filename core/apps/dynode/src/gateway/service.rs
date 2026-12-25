use bytes::Bytes;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use gem_tracing::{info_with_fields, path};
use http::StatusCode;
use http_server::ErrorBody;
use reqwest::header::{CACHE_CONTROL, HeaderMap, SET_COOKIE, VARY};
use reqwest::{Error as RequestError, Method};
use tokio::sync::RwLock;

use super::access::AccessLog;
use super::endpoint::Endpoint;
use super::proxy::{OutboundProxy, build_client};
use super::route::{MatchError, Route, match_route};
use crate::BoxError;
use crate::cache::{CacheStatus, RequestCache};
use crate::config::RoutesConfig;
use crate::metrics::Metrics;
use crate::proxy::{ProxyResponse, header_user_agent, transport};
use crate::response::upstream_status;

pub(crate) struct Gateway {
    routes: HashMap<String, Route>,
    proxies: HashMap<String, OutboundProxy>,
    cooldowns: RwLock<HashMap<String, Cooldown>>,
    cooldown: Duration,
    metrics: Metrics,
    cache: RequestCache,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Failure {
    status: u16,
    reason: &'static str,
}

struct Cooldown {
    until: Instant,
    failure: Failure,
}

impl Gateway {
    pub(crate) fn new(config: RoutesConfig, metrics: Metrics, cache: RequestCache) -> Result<Self, BoxError> {
        let RoutesConfig {
            headers, request, retry, proxies, routes, ..
        } = config;
        let direct_client = build_client(request.timeout, None)?;
        let proxies = proxies
            .unwrap_or_default()
            .into_iter()
            .map(|(name, config)| Ok((name, OutboundProxy::new(config, request.timeout)?)))
            .collect::<Result<HashMap<_, _>, RequestError>>()?;
        let routes = routes
            .into_iter()
            .map(|(service, route)| Route::new(service.clone(), route, &retry.statuses, &headers.forward, &direct_client, &proxies).map(|route| (service, route)))
            .collect::<Result<HashMap<_, _>, BoxError>>()?;
        for name in proxies.keys() {
            metrics.set_proxy_available(name, false);
        }

        Ok(Self {
            routes,
            proxies,
            cooldowns: RwLock::new(HashMap::new()),
            cooldown: retry.cooldown,
            metrics,
            cache,
        })
    }

    pub(crate) fn start(&self) {
        let mut routes = self.routes.keys().map(String::as_str).collect::<Vec<_>>();
        routes.sort_unstable();
        info_with_fields!(&format!("Routes: {}", routes.join(", ")));
        for (name, proxy) in &self.proxies {
            proxy.start_health_check(name.clone(), self.metrics.clone());
        }
    }

    pub(crate) async fn forward(&self, method: Method, uri: &str, headers: &HeaderMap, body: Bytes) -> Result<ProxyResponse, ErrorBody> {
        let route_match = match match_route(&self.routes, &method, uri, &body) {
            Ok(route_match) => route_match,
            Err(error) => {
                let (status, reason, message) = match error {
                    MatchError::NotFound => (StatusCode::NOT_FOUND, "route", "route not found"),
                    MatchError::NotAllowed => (StatusCode::FORBIDDEN, "allowlist", "request not allowed"),
                };
                let uri = path::redact(uri);
                AccessLog::rejected(&method, &uri, header_user_agent(headers), status.as_u16(), reason);
                return Err(ErrorBody::new(status, message));
            }
        };
        let route = route_match.route;
        let path = route_match.redacted_path();
        let source = route_match.source;
        let group = route_match.group;
        let access = AccessLog::new(source, group, route, &method, &path, header_user_agent(headers));
        access.request();
        let _inflight = self.metrics.track_inflight(source, group, &route.service);
        let cache_ttl = self.cache.provider_ttl(&route.group, &route.service, route_match.cache_path(), method.as_str(), &body);
        let cache_key = cache_ttl.map(|_| route_match.cache_key(&method, headers, &body));
        if let Some(key) = &cache_key {
            if let Some(response) = self.cache.get_provider(&route.group, &route.service, key) {
                self.metrics.record_cache_hit(source, group, &route.service, &path);
                self.metrics.record_response(source, group, &route.service, &path, response.status, response.cache_status());
                return Ok(response);
            }
            self.metrics.record_cache_miss(source, group, &route.service, &path);
        }
        let mut candidates = self.available_endpoints(route, &path).await.map_err(|failure| {
            access.unavailable(failure.status, failure.reason);
            self.metrics.record_response(source, group, &route.service, &path, failure.status, CacheStatus::Miss);
            ErrorBody::new(upstream_status(failure.status), "no endpoint is available")
        })?;
        route.prioritize_endpoints(&mut candidates).map_err(|error| ErrorBody::new(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?;

        let mut last_response: Option<(ProxyResponse, usize)> = None;
        let mut last_error = None;
        let mut pending_failover: Option<(usize, String)> = None;
        for endpoint_index in candidates {
            let endpoint = &route.endpoints[endpoint_index];
            if !self.endpoint_available(route, endpoint, &path).await {
                continue;
            }
            if let Some((failed_index, reason)) = pending_failover.take() {
                let failed = &route.endpoints[failed_index];
                if let Some((response, index)) = &last_response
                    && *index == failed_index
                {
                    access.failover(&failed.name, &failed.host, response.status);
                }
                self.metrics.record_failover(source, group, &route.service, &failed.name, &path, &reason);
            }
            let host = &endpoint.host;
            let target = match route_match.target_url(endpoint) {
                Ok(target) => target,
                Err(error) => {
                    access.response(&endpoint.name, host, StatusCode::BAD_REQUEST.as_u16());
                    self.metrics.record_response(source, group, &route.service, &path, StatusCode::BAD_REQUEST.as_u16(), CacheStatus::Miss);
                    return Err(ErrorBody::new(StatusCode::BAD_REQUEST, error.to_string()));
                }
            };
            if let Some(wait) = endpoint.throttle().await {
                self.metrics.record_throttle_wait(source, group, &route.service, &endpoint.name, wait);
            }
            if !self.endpoint_available(route, endpoint, &path).await {
                continue;
            }
            let started = Instant::now();
            match endpoint.send(&method, target, headers, &route.forward_headers, body.clone()).await {
                Ok((mut response, retry_after)) => {
                    let cacheable = cacheable_response(&response);
                    response.headers = transport::filter_headers(&response.headers, &route.forward_headers);
                    self.metrics.record_upstream_latency(source, group, &route.service, &endpoint.name, &path, response.status, started.elapsed());
                    self.metrics.record_request(source, group, &route.service, &endpoint.name, &path, response.status);
                    if route.should_retry(response.status) {
                        self.start_cooldown(route, endpoint_index, &path, Failure { status: response.status, reason: "cooldown" }, retry_after).await;
                        pending_failover = Some((endpoint_index, response.status.to_string()));
                        last_response = Some((response, endpoint_index));
                        continue;
                    }
                    access.response(&endpoint.name, host, response.status);
                    self.metrics.record_response(source, group, &route.service, &path, response.status, CacheStatus::Miss);
                    if cacheable && let (Some(ttl), Some(key)) = (cache_ttl, cache_key) {
                        self.cache.set_provider(&route.group, &route.service, key, response.clone(), ttl);
                    }
                    return Ok(response);
                }
                Err(error) => {
                    let reason = <&'static str>::from(&error);
                    self.metrics.record_request(source, group, &route.service, &endpoint.name, &path, StatusCode::BAD_GATEWAY.as_u16());
                    self.metrics.record_upstream_latency(source, group, &route.service, &endpoint.name, &path, StatusCode::BAD_GATEWAY.as_u16(), started.elapsed());
                    access.upstream_failed(&endpoint.name, host, &error);
                    self.start_cooldown(
                        route,
                        endpoint_index,
                        &path,
                        Failure {
                            status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                            reason,
                        },
                        None,
                    )
                    .await;
                    pending_failover = Some((endpoint_index, reason.to_string()));
                    last_error = Some(error.to_string());
                }
            }
        }

        if let Some((response, endpoint_index)) = last_response {
            let endpoint = &route.endpoints[endpoint_index];
            access.response(&endpoint.name, &endpoint.host, response.status);
            self.metrics.record_response(source, group, &route.service, &path, response.status, CacheStatus::Miss);
            return Ok(response);
        }
        let failure = self.available_endpoints(route, &path).await.err().unwrap_or(Failure {
            status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
            reason: "upstream",
        });
        let error = last_error.unwrap_or_else(|| failure.reason.to_string());
        access.unavailable(failure.status, &error);
        self.metrics.record_response(source, group, &route.service, &path, failure.status, CacheStatus::Miss);
        Err(ErrorBody::new(upstream_status(failure.status), format!("all upstream requests failed: {error}")))
    }

    async fn available_endpoints(&self, route: &Route, path: &str) -> Result<Vec<usize>, Failure> {
        let now = Instant::now();
        let mut cooldowns = self.cooldowns.write().await;
        cooldowns.retain(|_, cooldown| cooldown.until > now);
        let mut failures = Vec::new();
        let endpoints = route
            .endpoints
            .iter()
            .enumerate()
            .filter_map(|(index, endpoint)| {
                if !endpoint.is_available() {
                    failures.push(Failure {
                        status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                        reason: "proxy",
                    });
                    return None;
                }
                if let Some(cooldown) = cooldowns.get(&endpoint.cooldown_key(&route.group, &route.service, path)) {
                    failures.push(cooldown.failure);
                    return None;
                }
                Some(index)
            })
            .collect::<Vec<_>>();
        if !endpoints.is_empty() {
            return Ok(endpoints);
        }
        let Some(first) = failures.first().copied() else {
            return Err(Failure {
                status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                reason: "configuration",
            });
        };
        if failures.iter().all(|failure| *failure == first) {
            return Err(first);
        }
        if failures.iter().all(|failure| failure.reason == "cooldown") {
            return Err(Failure {
                status: failures.iter().fold(first.status, |status, failure| status.max(failure.status)),
                reason: "cooldown",
            });
        }
        Err(Failure {
            status: StatusCode::SERVICE_UNAVAILABLE.as_u16(),
            reason: "mixed",
        })
    }

    async fn endpoint_available(&self, route: &Route, endpoint: &Endpoint, path: &str) -> bool {
        is_live(&*self.cooldowns.read().await, route, endpoint, path, Instant::now())
    }

    async fn start_cooldown(&self, route: &Route, endpoint_index: usize, path: &str, failure: Failure, retry_after: Option<Duration>) {
        let now = Instant::now();
        let mut cooldowns = self.cooldowns.write().await;
        let fallback = route.endpoints.iter().enumerate().any(|(index, other)| index != endpoint_index && is_live(&cooldowns, route, other, path, now));
        let Some(duration) = retry_after.or(fallback.then_some(self.cooldown)) else {
            return;
        };
        let endpoint = &route.endpoints[endpoint_index];
        self.metrics.set_cooldown(&route.group, &route.service, &endpoint.name, path, duration);
        cooldowns.insert(endpoint.cooldown_key(&route.group, &route.service, path), Cooldown { until: now + duration, failure });
    }
}

fn is_live(cooldowns: &HashMap<String, Cooldown>, route: &Route, endpoint: &Endpoint, path: &str, now: Instant) -> bool {
    endpoint.is_available() && cooldowns.get(&endpoint.cooldown_key(&route.group, &route.service, path)).is_none_or(|cooldown| cooldown.until <= now)
}

fn cacheable_response(response: &ProxyResponse) -> bool {
    response.status == 200
        && !response.body.is_empty()
        && !response.headers.contains_key(SET_COOKIE)
        && !response.headers.get_all(CACHE_CONTROL).iter().any(|value| {
            value.to_str().map_or(true, |value| {
                value.split(',').any(|directive| {
                    ["no-store", "no-cache", "private"]
                        .iter()
                        .any(|restricted| directive.trim().split('=').next().is_some_and(|name| name.eq_ignore_ascii_case(restricted)))
                })
            })
        })
        && !response.headers.get_all(VARY).iter().any(|value| value.to_str().map_or(true, |value| value.split(',').any(|name| name.trim() == "*")))
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use config::{Config as FileConfig, File, FileFormat};
    use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderName};

    use super::*;
    use crate::config::routes::EndpointConfig;

    #[test]
    fn test_cacheable_response_honors_upstream_directives() {
        let response = ProxyResponse::new(200, HeaderMap::new(), Bytes::from_static(b"body"));
        assert!(cacheable_response(&response));
        for (header, value) in [
            (CACHE_CONTROL, "max-age=60, no-store"),
            (CACHE_CONTROL, "Private"),
            (CACHE_CONTROL, "no-cache=authorization"),
            (SET_COOKIE, "session=test"),
            (VARY, "Accept, *"),
        ] {
            let mut response = response.clone();
            response.headers.insert(header, value.parse().unwrap());
            assert!(!cacheable_response(&response));
        }
        assert!(!cacheable_response(&ProxyResponse::new(500, HeaderMap::new(), Bytes::from_static(b"body"))));
        assert!(!cacheable_response(&ProxyResponse::new(200, HeaderMap::new(), Bytes::new())));
    }

    #[test]
    fn test_route_header_inheritance() {
        let gateway = Gateway::new(RoutesConfig::mock(), Metrics::mock(), RequestCache::default()).unwrap();
        let routes = &gateway.routes;
        assert_eq!(routes["security_tronscan"].forward_headers, HashSet::from([ACCEPT, HeaderName::from_static("tron-pro-api-key")]));
        assert_eq!(routes["security_goplus"].forward_headers, HashSet::from([ACCEPT, AUTHORIZATION]));
        assert_eq!(routes["security_public"].forward_headers, HashSet::from([ACCEPT]));
    }

    #[test]
    fn test_invalid_route_configuration_rejects_startup() {
        let fixture = include_str!("../../testdata/route_headers.yml");
        for input in [
            fixture.replace("TRON-PRO-API-KEY", "invalid header"),
            fixture.replace("accept", "invalid header"),
            fixture.replace("endpoints: []", "endpoints: [{name: direct, url: 'https://example.invalid', proxy: missing}]"),
        ] {
            let config = FileConfig::builder().add_source(File::from_str(&input, FileFormat::Yaml)).build().unwrap().try_deserialize::<RoutesConfig>().unwrap();
            assert!(Gateway::new(config, Metrics::mock(), RequestCache::default()).is_err());
        }
    }

    #[tokio::test]
    async fn test_forward_returns_why_the_last_endpoint_failed() {
        let gateway = Gateway::mock_with_endpoints(vec![EndpointConfig {
            url: "http://127.0.0.1:1".to_string(),
            ..EndpointConfig::mock()
        }]);

        let error = gateway.forward(Method::GET, "/public/indexer_blockscout/secret-key?apikey=secret", &HeaderMap::new(), Bytes::new()).await.unwrap_err();

        assert_eq!(error.status, StatusCode::SERVICE_UNAVAILABLE);
        assert!(error.message.starts_with("all upstream requests failed: transport cause="), "{}", error.message);
        assert!(!error.message.contains("secret"));
    }

    #[tokio::test]
    async fn test_cooldowns_preserve_status_and_path() {
        let gateway = Gateway::mock();
        let route = gateway.routes.get("indexer_blockscout").unwrap();
        let failure = Failure {
            status: StatusCode::TOO_MANY_REQUESTS.as_u16(),
            reason: "cooldown",
        };
        for index in 0..route.endpoints.len() {
            gateway.start_cooldown(route, index, "/api/v2/addresses/:value/token-transfers", failure, Some(gateway.cooldown)).await;
        }

        let unavailable = gateway.available_endpoints(route, "/api/v2/addresses/:value/token-transfers").await.unwrap_err();
        assert_eq!(unavailable.status, StatusCode::TOO_MANY_REQUESTS.as_u16());
        assert_eq!(unavailable.reason, "cooldown");

        let available = gateway.available_endpoints(route, "/api/v2/addresses/:value/token-balances").await.unwrap();
        assert_eq!(available, vec![0, 1]);

        gateway
            .start_cooldown(
                route,
                0,
                "/mixed",
                Failure {
                    status: StatusCode::FORBIDDEN.as_u16(),
                    reason: "cooldown",
                },
                Some(gateway.cooldown),
            )
            .await;
        gateway.start_cooldown(route, 1, "/mixed", failure, Some(gateway.cooldown)).await;
        let unavailable = gateway.available_endpoints(route, "/mixed").await.unwrap_err();
        assert_eq!(unavailable.status, StatusCode::TOO_MANY_REQUESTS.as_u16());
        assert_eq!(unavailable.reason, "cooldown");
    }

    #[tokio::test]
    async fn test_cooldown_keeps_the_last_live_endpoint() {
        let gateway = Gateway::mock();
        let route = gateway.routes.get("indexer_blockscout").unwrap();
        let path = "/api/v2/stats";
        let failure = Failure {
            status: StatusCode::TOO_MANY_REQUESTS.as_u16(),
            reason: "cooldown",
        };

        gateway.start_cooldown(route, 0, path, failure, None).await;
        assert_eq!(gateway.available_endpoints(route, path).await.unwrap(), vec![1]);

        gateway.start_cooldown(route, 1, path, failure, None).await;
        assert_eq!(gateway.available_endpoints(route, path).await.unwrap(), vec![1]);

        gateway.start_cooldown(route, 1, path, failure, Some(Duration::from_secs(5))).await;
        assert_eq!(gateway.available_endpoints(route, path).await.unwrap_err(), failure);
    }
}
