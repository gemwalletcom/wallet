use serde::Deserialize;

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(transparent)]
pub struct PathAllowlist(Vec<PathRule>);

impl PathAllowlist {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn allows(&self, method: &str, path: &str) -> bool {
        self.is_empty() || self.0.iter().any(|rule| rule.matches(method, path))
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PathRule {
    pub path: String,
    pub method: String,
}

impl PathRule {
    pub fn matches(&self, method: &str, path: &str) -> bool {
        if method != self.method {
            return false;
        }
        path_matches(&self.path, path)
    }
}

pub(crate) fn path_matches(pattern: &str, path: &str) -> bool {
    match pattern.strip_suffix("/**") {
        Some(prefix) => path.strip_prefix(prefix).is_some_and(|rest| rest.starts_with('/')),
        None => path == pattern,
    }
}

pub(crate) fn path_without_query(path: &str) -> &str {
    path.split_once('?').map_or(path, |(path, _)| path)
}

pub(crate) fn path_route(path: &str) -> String {
    path_without_query(path).split('/').map(|segment| if is_value_segment(segment) { "*" } else { segment }).collect::<Vec<_>>().join("/")
}

fn is_value_segment(segment: &str) -> bool {
    segment.bytes().any(|byte| byte.is_ascii_digit()) && !is_version_segment(segment) && !segment.contains('.')
}

fn is_version_segment(segment: &str) -> bool {
    segment
        .strip_prefix('v')
        .is_some_and(|version| version.starts_with(|char: char| char.is_ascii_digit()) && version.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use config::{Config, File, FileFormat};

    use super::*;

    #[test]
    fn test_path_route_collapses_values() {
        for (path, route) in [
            ("/v1/blocks/by_height/1215808983?with_transactions=true", "/v1/blocks/by_height/*"),
            ("/v1/accounts/0x1/balance/0x1::aptos_coin::AptosCoin", "/v1/accounts/*/balance/*"),
            ("/api/v2/tx/a733e50f7a6162529ab1153841c8ef0b9943c2e004ec0e7ecd659d23b9f5b9d", "/api/v2/tx/*"),
            ("/api/v2/estimatefee/2", "/api/v2/estimatefee/*"),
            ("/cosmos/bank/v1beta1/balances/cosmos1qypqxpq9qcrsszg2pvxq6rs0zqg3yyc5lzv7xu", "/cosmos/bank/v1beta1/balances/*"),
            ("/v1/accounts/15oF4uVJwmo4TdGW7VfQxNLavjCXviqxT9S1MgbjMNHr6Sp5/balance-info", "/v1/accounts/*/balance-info"),
            ("/ledgers/60123456/payments", "/ledgers/*/payments"),
        ] {
            assert_eq!(path_route(path), route, "{path}");
        }
    }

    #[test]
    fn test_path_route_keeps_names() {
        for path in [
            "/",
            "/api/v2/",
            "/api/v3/traces",
            "/cosmos/base/tendermint/v1beta1/blocks/latest",
            "/wallet/gettransactioninfobyblocknum",
            "/sui.rpc.v2.LedgerService/BatchGetTransactions",
            "/osmosis/txfees/v1beta1/cur_eip_base_fee",
        ] {
            assert_eq!(path_route(path), path);
        }
    }

    #[test]
    fn test_allows_exact_path_and_method() {
        let allowlist = PathAllowlist::mock();

        assert!(allowlist.allows("POST", "/quote/v2"));
        assert!(allowlist.allows("GET", "/chains"));
        assert!(!allowlist.allows("GET", "/quote/v2"));
        assert!(!allowlist.allows("POST", "/chains"));
        assert!(!allowlist.allows("GET", "/execute"));
    }

    #[test]
    fn test_denies_path_prefix_without_wildcard() {
        let allowlist = PathAllowlist::mock();

        assert!(!allowlist.allows("GET", "/chains/"));
        assert!(!allowlist.allows("GET", "/chains/1"));
        assert!(!allowlist.allows("GET", "//chains"));
    }

    #[test]
    fn test_allows_wildcard_suffix() {
        let allowlist = PathAllowlist::mock();

        assert!(allowlist.allows("GET", "/api/v2/address/bc1qtest"));
        assert!(allowlist.allows("GET", "/api/v2/address/bc1qtest/utxo"));
        assert!(!allowlist.allows("GET", "/api/v2/address"));
        assert!(!allowlist.allows("GET", "/api/v2/addressbook/1"));
    }

    #[test]
    fn test_empty_allowlist_is_unrestricted() {
        let allowlist = PathAllowlist::default();

        assert!(allowlist.is_empty());
        assert!(allowlist.allows("DELETE", "/anything"));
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

        assert!(wrapper.allowlist.allows("GET", "/chains"));
        assert!(!wrapper.allowlist.allows("GET", "/other"));
    }
}
