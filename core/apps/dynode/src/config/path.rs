use serde::Deserialize;

use super::format::{Formats, format_name};
use super::params::ParamsPattern;

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(transparent)]
pub struct PathAllowlist(Vec<PathRule>);

impl PathAllowlist {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn allows(&self, method: &str, path: &str, query: Option<&str>, body: &[u8]) -> bool {
        self.is_empty() || self.0.iter().any(|rule| rule.matches(method, path, query, body, Formats::none()))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PathRule {
    pub path: String,
    pub method: String,
    #[serde(default)]
    pub params: Option<ParamsPattern>,
}

impl PathRule {
    pub fn matches(&self, method: &str, path: &str, query: Option<&str>, body: &[u8], formats: &Formats) -> bool {
        method == self.method && path_matches(&self.path, path, formats) && self.params.as_ref().is_none_or(|params| params.matches_request(query, body, formats))
    }
}

pub(crate) fn path_matches(pattern: &str, path: &str, formats: &Formats) -> bool {
    let (pattern, nested) = match pattern.strip_suffix("/**") {
        Some(prefix) => (prefix, true),
        None => (pattern, false),
    };
    let expected: Vec<&str> = pattern.split('/').collect();
    let segments: Vec<&str> = path.split('/').collect();
    let length_matches = if nested { segments.len() > expected.len() } else { segments.len() == expected.len() };
    length_matches && expected.iter().zip(&segments).all(|(expected, segment)| segment_matches(expected, segment, formats))
}

fn segment_matches(expected: &str, segment: &str, formats: &Formats) -> bool {
    match format_name(expected) {
        Some(name) => formats.matches(name, segment),
        None => expected == segment,
    }
}

pub(crate) fn split_query(path: &str) -> (&str, Option<&str>) {
    path.split_once('?').map_or((path, None), |(path, query)| (path, Some(query)))
}

pub(crate) fn path_without_query(path: &str) -> &str {
    split_query(path).0
}

#[cfg(test)]
mod tests {
    use config::{Config, File, FileFormat};

    use super::*;

    #[test]
    fn test_allows_exact_path_and_method() {
        let allowlist = PathAllowlist::mock();

        assert!(allowlist.allows("POST", "/quote/v2", None, b""));
        assert!(allowlist.allows("GET", "/chains", None, b""));
        assert!(!allowlist.allows("GET", "/quote/v2", None, b""));
        assert!(!allowlist.allows("POST", "/chains", None, b""));
        assert!(!allowlist.allows("GET", "/execute", None, b""));
    }

    #[test]
    fn test_denies_path_prefix_without_wildcard() {
        let allowlist = PathAllowlist::mock();

        assert!(!allowlist.allows("GET", "/chains/", None, b""));
        assert!(!allowlist.allows("GET", "/chains/1", None, b""));
        assert!(!allowlist.allows("GET", "//chains", None, b""));
    }

    #[test]
    fn test_allows_wildcard_suffix() {
        let allowlist = PathAllowlist::mock();

        assert!(allowlist.allows("GET", "/api/v2/address/bc1qtest", None, b""));
        assert!(allowlist.allows("GET", "/api/v2/address/bc1qtest/utxo", None, b""));
        assert!(!allowlist.allows("GET", "/api/v2/address", None, b""));
        assert!(!allowlist.allows("GET", "/api/v2/addressbook/1", None, b""));
    }

    #[test]
    fn test_empty_allowlist_is_unrestricted() {
        let allowlist = PathAllowlist::default();

        assert!(allowlist.is_empty());
        assert!(allowlist.allows("DELETE", "/anything", None, b""));
    }

    #[test]
    fn test_deserializes_from_yaml() {
        #[derive(Deserialize)]
        struct Wrapper {
            #[serde(default)]
            allowlist: PathAllowlist,
        }

        let input = "allowlist:\n  - path: /chains\n    method: GET\n";
        let wrapper = Config::builder().add_source(File::from_str(input, FileFormat::Yaml)).build().unwrap().try_deserialize::<Wrapper>().unwrap();

        assert!(wrapper.allowlist.allows("GET", "/chains", None, b""));
        assert!(!wrapper.allowlist.allows("GET", "/other", None, b""));
    }

    fn allowlist(yaml: &str) -> PathAllowlist {
        #[derive(Deserialize)]
        struct Wrapper {
            allowlist: PathAllowlist,
        }

        Config::builder().add_source(File::from_str(yaml, FileFormat::Yaml)).build().unwrap().try_deserialize::<Wrapper>().unwrap().allowlist
    }

    #[test]
    fn test_empty_params_allow_no_parameters() {
        let allowlist = allowlist("allowlist:\n  - path: /wallet/getblock\n    method: GET\n    params: {}\n");

        assert!(allowlist.allows("GET", "/wallet/getblock", None, b""));
        assert!(allowlist.allows("GET", "/wallet/getblock", Some(""), b"  "));
        assert!(!allowlist.allows("GET", "/wallet/getblock", Some("id_or_num=88367013&detail=true"), b""));
        assert!(!allowlist.allows("GET", "/wallet/getblock", Some("detail=false"), b""));
        assert!(!allowlist.allows("GET", "/wallet/getblock", None, br#"{"detail":true}"#));
    }

    #[test]
    fn test_params_limit_names_and_values() {
        let allowlist = allowlist("allowlist:\n  - path: /wallet/getblock\n    method: POST\n    params:\n      id_or_num: \"*\"\n      detail: false\n");

        assert!(allowlist.allows("POST", "/wallet/getblock", None, br#"{"id_or_num":"88367013","detail":false}"#));
        assert!(allowlist.allows("POST", "/wallet/getblock", Some("id_or_num=88367013&detail=false"), b""));
        assert!(allowlist.allows("POST", "/wallet/getblock", None, br#"{"id_or_num":"88367013"}"#));
        assert!(!allowlist.allows("POST", "/wallet/getblock", None, br#"{"id_or_num":"88367013","detail":true}"#));
        assert!(!allowlist.allows("POST", "/wallet/getblock", Some("detail=true"), b""));
        assert!(!allowlist.allows("POST", "/wallet/getblock", None, br#"{"visible":true}"#));
        assert!(!allowlist.allows("POST", "/wallet/getblock", None, b"[1]"));
        assert!(!allowlist.allows("POST", "/wallet/getblock", None, b"not json"));
    }

    #[test]
    fn test_format_segments_match_one_segment_each() {
        let formats: Formats = serde_json::from_value(serde_json::json!({ "transaction_id": { "chars": "hex", "length": 64 } })).unwrap();
        let id = "98dd4d9a586620f84e8066f1b015d663f9c0c94c4e0e02377840c3e6d43e2ad3";

        assert!(path_matches("/api/v2/tx/{transaction_id}", &format!("/api/v2/tx/{id}"), &formats));
        assert!(!path_matches("/api/v2/tx/{transaction_id}", "/api/v2/tx/mvp-bitcoin-4E84D2BC-2ADF-4AAA-8DDD-69B959EF9551", &formats));
        assert!(!path_matches("/api/v2/tx/{transaction_id}", &format!("/api/v2/tx/{id}/extra"), &formats));
        assert!(!path_matches("/api/v2/tx/{transaction_id}", &format!("/api/v2/tx/{id}"), Formats::none()));
        assert!(path_matches("/api/v2/tx/{transaction_id}/**", &format!("/api/v2/tx/{id}/extra"), &formats));
        assert!(!path_matches("/api/v2/tx/{transaction_id}/**", &format!("/api/v2/tx/{id}"), &formats));
    }

    #[test]
    fn test_rule_without_params_allows_any_parameters() {
        let allowlist = allowlist("allowlist:\n  - path: /wallet/getblock\n    method: GET\n");

        assert!(allowlist.allows("GET", "/wallet/getblock", Some("id_or_num=88367013&detail=true"), b"not json"));
    }
}
