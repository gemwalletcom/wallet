use std::borrow::Cow;
use std::error::Error;
use std::net::Ipv6Addr;

use async_trait::async_trait;
use config_keys::{RateLimit, RateLimitKey, RateLimitWindow};

use crate::{CacheKey, CacherClient};

pub const GLOBAL_RATE_LIMIT_SCOPE: &str = "global";

#[async_trait]
pub trait RateLimitCacher: Send + Sync {
    async fn consume(&self, key: RateLimitKey, scope: &str, limit: RateLimit) -> Result<bool, Box<dyn Error + Send + Sync>>;
}

#[async_trait]
impl RateLimitCacher for CacherClient {
    async fn consume(&self, key: RateLimitKey, scope: &str, limit: RateLimit) -> Result<bool, Box<dyn Error + Send + Sync>> {
        let scope = network_scope(scope);
        let mut allowed = true;
        for window in RateLimitWindow::ALL {
            allowed &= self.increment(CacheKey::RateLimit(key, &scope, window)).await? <= limit.get(window);
        }
        Ok(allowed)
    }
}

fn network_scope(scope: &str) -> Cow<'_, str> {
    match scope.parse::<Ipv6Addr>() {
        Ok(address) if address.to_ipv4_mapped().is_none() => Cow::Owned(Ipv6Addr::from_bits(address.to_bits() & (u128::MAX << 64)).to_string()),
        _ => Cow::Borrowed(scope),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_network_scope() {
        assert_eq!(network_scope("2001:db8:1:2:3:4:5:6"), "2001:db8:1:2::");
        assert_eq!(network_scope("2001:db8:1:2::9"), "2001:db8:1:2::");
        assert_eq!(network_scope("192.0.2.1"), "192.0.2.1");
        assert_eq!(network_scope("::ffff:192.0.2.1"), "::ffff:192.0.2.1");
        assert_eq!(network_scope("global"), "global");
    }
}
