use std::time::Duration;

use config_keys::{RateLimitKey, RateLimitWindow};
use primitives::{DAY, HOUR, MINUTE, SECONDS_PER_DAY};

const YEAR: Duration = Duration::from_secs(365 * SECONDS_PER_DAY);

#[derive(Clone, Copy)]
pub(crate) enum CacheKey<'a> {
    ReferralIpCheck(&'a str),

    InactiveDeviceObserver(&'a str),
    DeviceStreamEvents(&'a str, Duration),

    FetchCoinAddresses(&'a str, &'a str),
    FetchTokenAddresses(&'a str, &'a str),
    FetchNftAssetsAddresses(&'a str, &'a str),
    FetchAddressTransactions(&'a str, &'a str),

    FetchAssets(&'a str),
    FetchNftAsset(&'a str),
    Price(&'a str),
    PriceProviders,
    PriceMetadata(&'a str, Duration),
    PriceMissingMapping(&'a str, &'a str, Duration),

    FiatRates,
    FiatQuote(i32, i32, &'a str),
    FiatIpCheck(&'a str),
    AssetCatalog(Duration),
    SubscriptionAddressStatus(&'a str, &'a str, Duration),

    RateLimit(RateLimitKey, &'a str, RateLimitWindow),

    AuthNonce(&'a str, &'a str),
    AccessToken(&'a str, Duration),

    AddressStatus(&'a str, &'a str),

    JobStatus(&'a str),

    Markets,

    SwapDepositIds(&'a str),
    SwapSendAddresses(&'a str),

    ChartsHistory(&'a str),
    ChartCandles(&'a str, &'a str),

    AlerterStakeRewards(&'a str, &'a str),

    PerpetualActiveAddresses(&'a str),
    PerpetualPriorityAddresses(&'a str),
    PerpetualObserverCheckpoint(&'a str, &'a str),

    FetchTransaction(&'a str, &'a str),
    PendingTransactions(&'a str),
    TransactionCheckSchedule(&'a str),
    TransactionFeeEstimates(&'a str),

    ScanSafe(&'a str, &'a str, Duration),
}

impl CacheKey<'_> {
    pub(crate) fn key(&self) -> String {
        match self {
            Self::ReferralIpCheck(ip_address) => format!("referral:ip_check:{}", ip_address),
            Self::InactiveDeviceObserver(device_id) => format!("device:inactive_observer:{}", device_id),
            Self::DeviceStreamEvents(device_id, _) => format!("stream:device:events:{}", device_id),
            Self::FetchCoinAddresses(chain, address) => format!("fetch:coin_addresses:{}:{}", chain, address),
            Self::FetchTokenAddresses(chain, address) => format!("fetch:token_addresses:{}:{}", chain, address),
            Self::FetchNftAssetsAddresses(chain, address) => format!("fetch:nft_assets_addresses:{}:{}", chain, address),
            Self::FetchAddressTransactions(chain, address) => format!("fetch:address_transactions:{}:{}", chain, address),
            Self::FetchTransaction(chain, hash) => format!("fetch:transaction:{}:{}", chain, hash),
            Self::FetchAssets(asset_id) => format!("fetch:assets:{}", asset_id),
            Self::FetchNftAsset(asset_id) => format!("fetch:nft_asset:{}", asset_id),
            Self::Price(asset_id) => format!("prices:{}", asset_id),
            Self::PriceProviders => "prices:providers".to_string(),
            Self::PriceMetadata(id, _) => format!("prices:metadata:{}", id),
            Self::PriceMissingMapping(provider, id, _) => format!("prices:missing_mapping:{}:{}", provider, id),
            Self::FiatRates => "fiat:rates".to_string(),
            Self::FiatQuote(device_id, wallet_id, quote_id) => format!("fiat:quote:{}:{}:{}", device_id, wallet_id, quote_id),
            Self::FiatIpCheck(ip_address) => format!("fiat:ip_check:{}", ip_address),
            Self::AssetCatalog(_) => "assets:catalog".to_string(),
            Self::SubscriptionAddressStatus(chain, address, _) => format!("subscriptions:address_status:{}:{}", chain, address),
            Self::RateLimit(key, scope, window) => format!("rate_limit:{}:{}:{}", key.as_ref(), window.as_ref(), scope),
            Self::AuthNonce(device_id, nonce) => format!("auth:nonce:{}:{}", device_id, nonce),
            Self::AccessToken(provider, _) => format!("access_token:{}", provider),
            Self::AddressStatus(chain, address) => format!("address:status:{}:{}", chain, address),
            Self::JobStatus(name) => format!("jobs:status:{}", name),
            Self::Markets => "markets:markets".to_string(),
            Self::SwapDepositIds(provider) => format!("swap:deposit_ids:{}", provider),
            Self::SwapSendAddresses(provider) => format!("swap:send_addresses:{}", provider),
            Self::ChartsHistory(provider) => format!("charts:history:{}", provider),
            Self::ChartCandles(price_id, period) => format!("charts:candles:{}:{}", price_id, period),
            Self::AlerterStakeRewards(chain, address) => format!("alerter:stake_rewards:{}:{}", chain, address),
            Self::PerpetualActiveAddresses(chain) => format!("perpetual:active:{}", chain),
            Self::PerpetualPriorityAddresses(chain) => format!("perpetual:priority_addresses:{}", chain),
            Self::PerpetualObserverCheckpoint(chain, address) => format!("perpetual:last_seen:{}:{}", chain, address),
            Self::PendingTransactions(chain) => format!("transactions:pending:{}", chain),
            Self::TransactionCheckSchedule(queue) => format!("transactions:check_schedule:{}", queue),
            Self::TransactionFeeEstimates(chain) => format!("transactions:fee_estimates:{}", chain),
            Self::ScanSafe(scan_type, target, _) => format!("scan:safe:{}:{}", scan_type, target),
        }
    }

    pub(crate) fn ttl(&self) -> Duration {
        match self {
            Self::ReferralIpCheck(_) => DAY,
            Self::InactiveDeviceObserver(_) => 30 * DAY,
            Self::DeviceStreamEvents(_, ttl) => *ttl,
            Self::FetchCoinAddresses(_, _) => 7 * DAY,
            Self::FetchTokenAddresses(_, _) => 30 * DAY,
            Self::FetchNftAssetsAddresses(_, _) => 30 * DAY,
            Self::FetchAddressTransactions(_, _) => 30 * DAY,
            Self::FetchTransaction(_, _) => 30 * DAY,
            Self::FetchAssets(_) => 30 * DAY,
            Self::FetchNftAsset(_) => HOUR,
            Self::Price(_) => 30 * DAY,
            Self::PriceProviders => MINUTE,
            Self::PriceMetadata(_, ttl) | Self::PriceMissingMapping(_, _, ttl) => *ttl,
            Self::FiatRates => DAY,
            Self::FiatQuote(_, _, _) => 15 * MINUTE,
            Self::FiatIpCheck(_) => DAY,
            Self::AssetCatalog(ttl) => *ttl,
            Self::SubscriptionAddressStatus(_, _, ttl) => *ttl,
            Self::RateLimit(_, _, window) => window.duration(),
            Self::AuthNonce(_, _) => 5 * MINUTE,
            Self::AccessToken(_, ttl) => *ttl,
            Self::AddressStatus(_, _) => YEAR,
            Self::JobStatus(_) => 7 * DAY,
            Self::Markets => DAY,
            Self::SwapDepositIds(_) => 30 * DAY,
            Self::SwapSendAddresses(_) => 7 * DAY,
            Self::ChartsHistory(_) => 10 * YEAR,
            Self::ChartCandles(_, _) => DAY,
            Self::AlerterStakeRewards(_, _) => 30 * DAY,
            Self::PerpetualActiveAddresses(_) => 30 * DAY,
            Self::PerpetualPriorityAddresses(_) => 2 * HOUR,
            Self::PerpetualObserverCheckpoint(_, _) => 30 * DAY,
            Self::PendingTransactions(_) | Self::TransactionCheckSchedule(_) => 30 * DAY,
            Self::TransactionFeeEstimates(_) => 5 * YEAR,
            Self::ScanSafe(_, _, ttl) => *ttl,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CacheKey, DAY, HOUR, MINUTE, YEAR};

    #[test]
    fn test_fetch_transaction() {
        let key = CacheKey::FetchTransaction("ethereum", "0x123");
        assert_eq!(key.key(), "fetch:transaction:ethereum:0x123");
        assert_eq!(key.ttl(), 30 * DAY);
    }

    #[test]
    fn test_scan_safe() {
        let key = CacheKey::ScanSafe("website", "example.com", HOUR);
        assert_eq!(key.key(), "scan:safe:website:example.com");
        assert_eq!(key.ttl(), HOUR);
    }

    #[test]
    fn test_fee_estimates_schema_and_retention() {
        assert_eq!(CacheKey::TransactionFeeEstimates("tron").key(), "transactions:fee_estimates:tron");
        assert_eq!(CacheKey::TransactionFeeEstimates("tron").ttl(), 5 * YEAR);
    }

    #[test]
    fn test_fiat_quote() {
        let key = CacheKey::FiatQuote(1, 2, "quote");
        assert_eq!(key.key(), "fiat:quote:1:2:quote");
        assert_eq!(key.ttl(), 15 * MINUTE);
    }

    #[test]
    fn test_ip_checks_last_one_day() {
        assert_eq!(CacheKey::ReferralIpCheck("1.1.1.1").ttl(), DAY);
        assert_eq!(CacheKey::FiatIpCheck("1.1.1.1").ttl(), DAY);
    }
}
