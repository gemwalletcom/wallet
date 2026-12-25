use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};

use gem_crypto::{CryptoError, random};
use gem_tracing::path;
use reqwest::header::{HeaderMap, HeaderName};
use reqwest::{Client, Method};
use url::Url;

use super::endpoint::Endpoint;
use super::proxy::OutboundProxy;
use crate::BoxError;
use crate::cache;
use crate::config::path::{PathAllowlist, split_query};
use crate::config::routes::{RouteConfig, Selection};

pub(super) struct Route {
    pub(super) group: String,
    groups: Vec<String>,
    pub(super) service: String,
    selection: Selection,
    cursor: AtomicUsize,
    statuses: Vec<u16>,
    allowlist: PathAllowlist,
    pub(super) endpoints: Vec<Endpoint>,
    pub(super) forward_headers: HashSet<HeaderName>,
}

pub(super) struct RouteMatch<'a> {
    pub(super) source: &'a str,
    pub(super) group: &'a str,
    pub(super) route: &'a Route,
    remainder: &'a str,
    query: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum MatchError {
    NotFound,
    NotAllowed,
}

impl Route {
    pub(super) fn new(service: String, config: RouteConfig, default_statuses: &[u16], default_headers: &[String], direct_client: &Client, proxies: &HashMap<String, OutboundProxy>) -> Result<Self, BoxError> {
        let forward_headers = default_headers
            .iter()
            .chain(config.headers.iter().flat_map(|headers| &headers.forward))
            .map(|header| HeaderName::from_bytes(header.as_bytes()))
            .collect::<Result<HashSet<_>, _>>()?;
        let statuses = config.retry.map_or_else(|| default_statuses.to_vec(), |retry| retry.statuses);
        let rate = config.rate;
        let group = config.groups.first().cloned().ok_or("route must configure at least one group")?;
        let endpoints = config.endpoints.into_iter().map(|endpoint| Endpoint::new(endpoint, rate, direct_client, proxies)).collect::<Result<Vec<_>, BoxError>>()?;
        Ok(Self {
            group,
            groups: config.groups,
            service,
            selection: config.selection,
            cursor: AtomicUsize::new(0),
            statuses,
            allowlist: config.allowlist,
            endpoints,
            forward_headers,
        })
    }

    pub(super) fn allows(&self, method: &Method, path: &str, query: Option<&str>, body: &[u8]) -> bool {
        self.allowlist.allows(method.as_str(), path, query, body)
    }

    pub(super) fn should_retry(&self, status: u16) -> bool {
        self.statuses.contains(&status)
    }

    pub(super) fn prioritize_endpoints(&self, endpoints: &mut [usize]) -> Result<(), CryptoError> {
        match self.selection {
            Selection::Ordered => {}
            Selection::Random => random::shuffle(endpoints)?,
            Selection::RoundRobin => {
                let offset = self.cursor.fetch_add(1, Ordering::Relaxed) % endpoints.len();
                endpoints.rotate_left(offset);
            }
        }
        Ok(())
    }
}

impl RouteMatch<'_> {
    pub(super) fn redacted_path(&self) -> String {
        path::redact(self.remainder)
    }

    pub(super) fn cache_path(&self) -> &str {
        self.remainder
    }

    pub(super) fn cache_key(&self, method: &Method, headers: &HeaderMap, body: &[u8]) -> String {
        let mut values = vec![self.source.as_bytes(), method.as_str().as_bytes(), self.remainder.as_bytes(), self.query.unwrap_or("").as_bytes(), body];
        let mut headers = headers.iter().filter(|(name, _)| self.route.forward_headers.contains(*name)).collect::<Vec<_>>();
        headers.sort_by_key(|(name, _)| name.as_str());
        for (name, value) in headers {
            values.extend([name.as_str().as_bytes(), value.as_bytes()]);
        }
        cache::digest(&values)
    }

    pub(super) fn target_url(&self, endpoint: &Endpoint) -> Result<Url, url::ParseError> {
        let mut url = Url::parse(&gem_client::build_request_url(endpoint.url.as_str(), self.remainder))?;
        if let Some(query) = self.query {
            url.set_query(Some(query));
        }
        if !endpoint.query.is_empty() {
            let mut query = url
                .query_pairs()
                .filter(|(name, _)| !endpoint.query.contains_key(name.as_ref()))
                .map(|(name, value)| (name.into_owned(), value.into_owned()))
                .collect::<Vec<_>>();
            query.extend(endpoint.query.iter().map(|(name, value)| (name.clone(), value.clone())));
            url.set_query(None);
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }
}

pub(super) fn match_route<'a>(routes: &'a HashMap<String, Route>, method: &Method, uri: &'a str, body: &[u8]) -> Result<RouteMatch<'a>, MatchError> {
    let (path, query) = split_query(uri);
    let path = path.strip_prefix('/').ok_or(MatchError::NotFound)?;
    let (source, path) = path.split_once('/').ok_or(MatchError::NotFound)?;
    if source.is_empty() {
        return Err(MatchError::NotFound);
    }
    let (route, group, remainder) = match find_route(routes, path) {
        Some((route, remainder)) => (route, route.group.as_str(), remainder),
        None => {
            let (name, path) = path.split_once('/').ok_or(MatchError::NotFound)?;
            let (route, remainder) = find_route(routes, path).ok_or(MatchError::NotFound)?;
            let group = route.groups.iter().find(|group| *group == name).ok_or(MatchError::NotFound)?;
            (route, group.as_str(), remainder)
        }
    };
    if !is_canonical(remainder) || !route.allows(method, remainder, query, body) {
        return Err(MatchError::NotAllowed);
    }
    Ok(RouteMatch { source, group, route, remainder, query })
}

fn find_route<'a>(routes: &'a HashMap<String, Route>, path: &'a str) -> Option<(&'a Route, &'a str)> {
    path.match_indices('/').map(|(index, _)| index).chain([path.len()]).find_map(|index| {
        let (name, remainder) = path.split_at(index);
        Some((routes.get(name)?, remainder))
    })
}

fn is_canonical(path: &str) -> bool {
    path.is_empty() || Url::parse("http://0.0.0.0").and_then(|base| base.join(path)).is_ok_and(|url| url.path() == path)
}

#[cfg(test)]
mod tests {
    use reqwest::header::{AUTHORIZATION, HeaderValue};
    use serde_json::json;

    use super::*;

    #[test]
    fn test_cache_key_isolates_request_context() {
        let mut route = Route::mock("prices", "provider");
        route.forward_headers.insert(AUTHORIZATION);
        let headers = HeaderMap::from_iter([(AUTHORIZATION, HeaderValue::from_static("Bearer first"))]);
        let request = RouteMatch {
            source: "api",
            group: "prices",
            route: &route,
            remainder: "/quote",
            query: Some("asset=one"),
        };
        let key = request.cache_key(&Method::POST, &headers, b"first");
        assert_eq!(key, request.cache_key(&Method::POST, &headers, b"first"));
        assert_ne!(key, request.cache_key(&Method::GET, &headers, b"first"));
        assert_ne!(key, request.cache_key(&Method::POST, &headers, b"second"));
        assert_ne!(key, request.cache_key(&Method::POST, &HeaderMap::new(), b"first"));
        for (source, remainder, query) in [("parser", "/quote", Some("asset=one")), ("api", "/other", Some("asset=one")), ("api", "/quote", Some("asset=two"))] {
            let other = RouteMatch {
                source,
                group: "prices",
                route: &route,
                remainder,
                query,
            };
            assert_ne!(key, other.cache_key(&Method::POST, &headers, b"first"));
        }
    }

    #[test]
    fn test_match_route() {
        let routes = HashMap::from([("tonapi".to_string(), Route::mock("prices", "tonapi")), ("tonapi_rates".to_string(), Route::mock("prices", "tonapi_rates"))]);
        for source in ["api", "consumer", "parser"] {
            let uri = format!("/{source}/tonapi_rates/v2");
            let matched = match_route(&routes, &Method::GET, &uri, b"").unwrap();
            assert_eq!(matched.source, source);
            assert_eq!(matched.route.group, "prices");
            assert_eq!(matched.route.service, "tonapi_rates");
            assert_eq!(matched.redacted_path(), "/v2");
        }
        for uri in ["/", "//tonapi/v2", "/api", "/api/prices", "/api/nft/opensea/v2", "/api/tonapi-other"] {
            assert_eq!(match_route(&routes, &Method::GET, uri, b"").err(), Some(MatchError::NotFound));
        }
    }

    #[test]
    fn test_match_route_groups() {
        let routes = HashMap::from([
            ("alchemy".to_string(), Route::mock_groups(&["indexer", "nft"], "alchemy")),
            ("near-intents/1click".to_string(), Route::mock("swap", "near-intents/1click")),
            ("tonapi".to_string(), Route::mock("prices", "tonapi")),
        ]);
        for (uri, group, service, path) in [
            ("/api/alchemy/v2", "indexer", "alchemy", "/v2"),
            ("/api/indexer/alchemy/v2", "indexer", "alchemy", "/v2"),
            ("/api/nft/alchemy/nft/v3/getNFTsForOwner?owner=0xabc", "nft", "alchemy", "/nft/v3/getNFTsForOwner"),
            ("/api/nft/alchemy", "nft", "alchemy", ""),
            ("/api/prices/tonapi/v2", "prices", "tonapi", "/v2"),
            ("/api/near-intents/1click/v0/status", "swap", "near-intents/1click", "/v0/status"),
            ("/api/swap/near-intents/1click/v0/status", "swap", "near-intents/1click", "/v0/status"),
        ] {
            let matched = match_route(&routes, &Method::GET, uri, b"").unwrap();
            assert_eq!((matched.group, matched.route.service.as_str(), matched.redacted_path().as_str()), (group, service, path), "{uri}");
        }
        for uri in [
            "/api/swap/alchemy/v2",
            "/api/nft/tonapi/v2",
            "/api/nft",
            "/api/nft/",
            "/api/nft/nft/alchemy/v2",
            "/api/swap/near-intents/v0/status",
            "/api/near-intents/1click-other",
        ] {
            assert_eq!(match_route(&routes, &Method::GET, uri, b"").err(), Some(MatchError::NotFound), "{uri}");
        }
    }

    #[test]
    fn test_match_route_paths() {
        let relay = Route {
            allowlist: serde_json::from_value(json!([
                { "path": "/quote/v2", "method": "POST" },
                { "path": "/chains", "method": "GET" }
            ]))
            .unwrap(),
            ..Route::mock("swap", "relay")
        };
        let routes = HashMap::from([("relay".to_string(), relay), ("jupiter".to_string(), Route::mock("swap", "jupiter"))]);
        assert!(match_route(&routes, &Method::POST, "/worker/relay/quote/v2", b"").is_ok());
        assert!(match_route(&routes, &Method::GET, "/worker/relay/chains", b"").is_ok());
        assert_eq!(match_route(&routes, &Method::GET, "/worker/relay/quote/v2", b"").err(), Some(MatchError::NotAllowed));
        assert_eq!(match_route(&routes, &Method::POST, "/worker/relay/execute", b"").err(), Some(MatchError::NotAllowed));
        assert!(match_route(&routes, &Method::POST, "/worker/jupiter/execute", b"").is_ok());
    }

    #[test]
    fn test_match_route_refuses_paths_the_target_url_resolves() {
        let blockscout = Route {
            allowlist: serde_json::from_value(json!([{ "path": "/api/v2/addresses/**", "method": "GET" }])).unwrap(),
            ..Route::mock("indexer", "blockscout")
        };
        let routes = HashMap::from([("blockscout".to_string(), blockscout)]);
        assert!(match_route(&routes, &Method::GET, "/worker/blockscout/api/v2/addresses/0xabc?limit=1", b"").is_ok());
        for uri in [
            "/worker/blockscout/api/v2/addresses/../../../admin",
            "/worker/blockscout/api/v2/addresses/%2e%2e/%2E%2e/%2e./admin",
            "/worker/blockscout/api/v2/addresses/.%2e\\..\\admin",
            "/worker/blockscout/api/v2/addresses/./0xabc",
        ] {
            assert_eq!(match_route(&routes, &Method::GET, uri, b"").err(), Some(MatchError::NotAllowed), "{uri}");
        }
    }

    #[test]
    fn test_target_url() {
        let routes = HashMap::from([("tonapi".to_string(), Route::mock("prices", "tonapi"))]);
        let matched = match_route(&routes, &Method::GET, "/worker/tonapi/v2/rates/TON%2FUSD?currency=usd", b"").unwrap();
        assert_eq!(matched.target_url(&Endpoint::mock("https://tonapi.io/api/")).unwrap().as_str(), "https://tonapi.io/api/v2/rates/TON%2FUSD?currency=usd");
    }

    #[test]
    fn test_target_url_without_suffix() {
        let routes = HashMap::from([("sui".to_string(), Route::mock("indexer", "sui"))]);
        let matched = match_route(&routes, &Method::POST, "/parser/sui", b"").unwrap();
        assert_eq!(matched.target_url(&Endpoint::mock("https://graphql.mainnet.sui.io/graphql")).unwrap().as_str(), "https://graphql.mainnet.sui.io/graphql");
        assert_eq!(
            matched.target_url(&Endpoint::mock("https://sui.blockpi.network/v1/graphql/key")).unwrap().as_str(),
            "https://sui.blockpi.network/v1/graphql/key"
        );
    }

    #[test]
    fn test_target_credentials() {
        let routes = HashMap::from([("blockscout".to_string(), Route::mock("indexer", "blockscout"))]);
        let matched = match_route(&routes, &Method::GET, "/worker/blockscout/api?apikey=client&chain=1", b"").unwrap();
        let mut endpoint = Endpoint::mock("https://api.blockscout.com");
        endpoint.query = HashMap::from([("apikey".to_string(), "secret".to_string())]);
        assert_eq!(matched.target_url(&endpoint).unwrap().as_str(), "https://api.blockscout.com/api?chain=1&apikey=secret");
    }

    #[test]
    fn test_should_retry() {
        let route = Route::mock("prices", "tonapi");
        assert!(route.should_retry(429));
        assert!(!route.should_retry(400));
    }

    #[test]
    fn test_prioritize_endpoints() {
        let route = Route {
            selection: Selection::RoundRobin,
            ..Route::mock("indexer", "blockscout")
        };
        let orders = (0..4)
            .map(|_| {
                let mut endpoints = vec![0, 1];
                route.prioritize_endpoints(&mut endpoints).unwrap();
                endpoints
            })
            .collect::<Vec<_>>();

        assert_eq!(orders, vec![vec![0, 1], vec![1, 0], vec![0, 1], vec![1, 0]]);
    }
}
