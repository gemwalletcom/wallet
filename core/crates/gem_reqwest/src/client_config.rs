use std::time::Duration;

use gem_client::DEFAULT_REQUEST_TIMEOUT;

const GEM_WALLET_USER_AGENT: &str = concat!("Gem/Rust/", env!("CARGO_PKG_VERSION"));
const FAILED_TO_BUILD_REQWEST_CLIENT: &str = "Failed to build reqwest client";

#[derive(Debug, Clone, Copy, strum::Display)]
pub enum Service {
    Agent,
    Api,
    Checker,
    Consumer,
    Daemon,
    Parser,
}

pub fn service_user_agent(service: Service, detail: Option<&str>) -> String {
    let user_agent = format!("Gem/{service}/{}", env!("CARGO_PKG_VERSION"));
    match detail {
        Some(detail) => format!("{user_agent} ({detail})"),
        None => user_agent,
    }
}

pub fn builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(GEM_WALLET_USER_AGENT)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(DEFAULT_REQUEST_TIMEOUT)
        .connect_timeout(Duration::from_secs(15))
        .pool_idle_timeout(Duration::from_secs(90))
        .pool_max_idle_per_host(20)
        .tcp_keepalive(Duration::from_secs(60))
        .http2_keep_alive_interval(Duration::from_secs(30))
        .http2_keep_alive_while_idle(true)
        .gzip(true)
        .deflate(true)
}

pub fn reqwest_client() -> reqwest::Client {
    builder().build().expect(FAILED_TO_BUILD_REQWEST_CLIENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_service_user_agent() {
        let version = env!("CARGO_PKG_VERSION");

        assert_eq!(service_user_agent(Service::Api, None), format!("Gem/Api/{version}"));
        assert_eq!(service_user_agent(Service::Daemon, Some("staking_apy")), format!("Gem/Daemon/{version} (staking_apy)"));
    }
}
