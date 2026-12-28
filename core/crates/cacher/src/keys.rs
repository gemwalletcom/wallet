use std::time::Duration;

use config_keys::{CacheRetentionKey, RateLimitKey, RateLimitWindow};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CacheRetention {
    Config(CacheRetentionKey),
    Value(Duration),
}

#[derive(Clone, Copy)]
pub(crate) enum CacheKey<'a> {
    ReferralIpCheck(&'a str),

    InactiveDeviceObserver(&'a str),
    DeviceStreamEvents(&'a str, Duration),

    FetchCoinAddresses(&'a str, &'a str),
    FetchBalanceChanges(i32),
    FetchTokenAddresses(&'a str, &'a str),
    FetchNftAssetsAddresses(&'a str, &'a str),
    FetchAddressTransactions(&'a str, &'a str),

    FetchAssets(&'a str),
    FetchNftAsset(&'a str),
    NftAssetIds(&'a str, &'a str),
    Price(&'a str, Duration),
    PriceProviders,
    PriceMetadata(&'a str, Duration),
    PriceMissingMapping(&'a str, &'a str, Duration),

    FiatRates,
    FiatQuote(i32, i32, &'a str),
    FiatIpCheck(&'a str),
    AssetCatalog(Duration),

    RateLimit(RateLimitKey, &'a str, RateLimitWindow),

    AuthNonce(&'a str, &'a str),
    AccessToken(&'a str, Duration),

    AddressStatus(&'a str, &'a str),
    LastAddressStatus(&'a str, &'a str),

    JobStatus(&'a str),

    Markets,
    MarketChart(&'a str, &'a str),

    SwapDepositIds(&'a str),
    SwapSendAddresses(&'a str),

    ChartsHistory(&'a str),
    ChartCandles(&'a str, &'a str),

    AlerterStakeRewards(&'a str, &'a str),
    AlerterStakeRewardsDevice(&'a str, Duration),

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
            Self::FetchBalanceChanges(wallet_id) => format!("fetch:balance_changes:{}", wallet_id),
            Self::FetchTokenAddresses(chain, address) => format!("fetch:token_addresses:{}:{}", chain, address),
            Self::FetchNftAssetsAddresses(chain, address) => format!("fetch:nft_assets_addresses:{}:{}", chain, address),
            Self::FetchAddressTransactions(chain, address) => format!("fetch:address_transactions:{}:{}", chain, address),
            Self::FetchTransaction(chain, hash) => format!("fetch:transaction:{}:{}", chain, hash),
            Self::FetchAssets(asset_id) => format!("fetch:assets:{}", asset_id),
            Self::FetchNftAsset(asset_id) => format!("fetch:nft_asset:{}", asset_id),
            Self::NftAssetIds(chain, address) => format!("nft:asset_ids:{}:{}", chain, address),
            Self::Price(asset_id, _) => format!("prices:{}", asset_id),
            Self::PriceProviders => "prices:providers".to_string(),
            Self::PriceMetadata(id, _) => format!("prices:metadata:{}", id),
            Self::PriceMissingMapping(provider, id, _) => format!("prices:missing_mapping:{}:{}", provider, id),
            Self::FiatRates => "fiat:rates".to_string(),
            Self::FiatQuote(device_id, wallet_id, quote_id) => format!("fiat:quote:{}:{}:{}", device_id, wallet_id, quote_id),
            Self::FiatIpCheck(ip_address) => format!("fiat:ip_check:{}", ip_address),
            Self::AssetCatalog(_) => "assets:catalog".to_string(),
            Self::RateLimit(key, scope, window) => format!("rate_limit:{}:{}:{}", key.as_ref(), window.as_ref(), scope),
            Self::AuthNonce(device_id, nonce) => format!("auth:nonce:{}:{}", device_id, nonce),
            Self::AccessToken(provider, _) => format!("access_token:{}", provider),
            Self::AddressStatus(chain, address) => format!("address:statuses:{}:{}", chain, address),
            Self::LastAddressStatus(chain, address) => format!("address:last_statuses:{}:{}", chain, address),
            Self::JobStatus(name) => format!("jobs:status:{}", name),
            Self::Markets => "markets:markets".to_string(),
            Self::MarketChart(metric, period) => format!("markets:chart:{}:{}", metric, period),
            Self::SwapDepositIds(provider) => format!("swap:deposit_ids:{}", provider),
            Self::SwapSendAddresses(provider) => format!("swap:send_addresses:{}", provider),
            Self::ChartsHistory(provider) => format!("charts:history:{}", provider),
            Self::ChartCandles(price_id, period) => format!("charts:candles:{}:{}", price_id, period),
            Self::AlerterStakeRewards(chain, address) => format!("alerter:stake_rewards:{}:{}", chain, address),
            Self::AlerterStakeRewardsDevice(device_id, _) => format!("alerter:stake_rewards:device:{}", device_id),
            Self::PerpetualActiveAddresses(chain) => format!("perpetual:active:{}", chain),
            Self::PerpetualPriorityAddresses(chain) => format!("perpetual:priority_addresses:{}", chain),
            Self::PerpetualObserverCheckpoint(chain, address) => format!("perpetual:last_seen:{}:{}", chain, address),
            Self::PendingTransactions(chain) => format!("transactions:pending:{}", chain),
            Self::TransactionCheckSchedule(queue) => format!("transactions:check_schedule:{}", queue),
            Self::TransactionFeeEstimates(chain) => format!("transactions:fee_estimates:{}", chain),
            Self::ScanSafe(scan_type, target, _) => format!("scan:safe:{}:{}", scan_type, target),
        }
    }

    pub(crate) fn retention(&self) -> CacheRetention {
        match self {
            Self::ReferralIpCheck(_) | Self::FiatIpCheck(_) => CacheRetention::Config(CacheRetentionKey::IpCheck),
            Self::InactiveDeviceObserver(_) => CacheRetention::Config(CacheRetentionKey::InactiveDevice),
            Self::FetchCoinAddresses(_, _) => CacheRetention::Config(CacheRetentionKey::CoinAddresses),
            Self::FetchBalanceChanges(_) => CacheRetention::Config(CacheRetentionKey::BalanceChanges),
            Self::FetchTokenAddresses(_, _) | Self::FetchNftAssetsAddresses(_, _) | Self::FetchAddressTransactions(_, _) | Self::FetchTransaction(_, _) | Self::FetchAssets(_) => CacheRetention::Config(CacheRetentionKey::ProcessedPayload),
            Self::FetchNftAsset(_) => CacheRetention::Config(CacheRetentionKey::NftAsset),
            Self::NftAssetIds(_, _) => CacheRetention::Config(CacheRetentionKey::NftAssetIds),
            Self::PriceProviders => CacheRetention::Config(CacheRetentionKey::PriceProviders),
            Self::FiatRates => CacheRetention::Config(CacheRetentionKey::FiatRates),
            Self::FiatQuote(_, _, _) => CacheRetention::Config(CacheRetentionKey::FiatQuote),
            Self::AuthNonce(_, _) => CacheRetention::Config(CacheRetentionKey::AuthNonce),
            Self::AddressStatus(_, _) => CacheRetention::Config(CacheRetentionKey::AddressStatus),
            Self::LastAddressStatus(_, _) => CacheRetention::Config(CacheRetentionKey::LastAddressStatus),
            Self::JobStatus(_) => CacheRetention::Config(CacheRetentionKey::JobStatus),
            Self::Markets | Self::MarketChart(_, _) => CacheRetention::Config(CacheRetentionKey::Markets),
            Self::SwapDepositIds(_) => CacheRetention::Config(CacheRetentionKey::SwapDepositIds),
            Self::SwapSendAddresses(_) => CacheRetention::Config(CacheRetentionKey::SwapSendAddresses),
            Self::ChartsHistory(_) => CacheRetention::Config(CacheRetentionKey::ChartsHistory),
            Self::ChartCandles(_, _) => CacheRetention::Config(CacheRetentionKey::ChartCandles),
            Self::AlerterStakeRewards(_, _) => CacheRetention::Config(CacheRetentionKey::StakeRewardsAlert),
            Self::PerpetualActiveAddresses(_) | Self::PerpetualObserverCheckpoint(_, _) => CacheRetention::Config(CacheRetentionKey::PerpetualAddresses),
            Self::PerpetualPriorityAddresses(_) => CacheRetention::Config(CacheRetentionKey::PerpetualPriorityAddresses),
            Self::PendingTransactions(_) | Self::TransactionCheckSchedule(_) => CacheRetention::Config(CacheRetentionKey::TransactionStatus),
            Self::TransactionFeeEstimates(_) => CacheRetention::Config(CacheRetentionKey::TransactionFeeEstimates),
            Self::DeviceStreamEvents(_, ttl)
            | Self::Price(_, ttl)
            | Self::PriceMetadata(_, ttl)
            | Self::PriceMissingMapping(_, _, ttl)
            | Self::AssetCatalog(ttl)
            | Self::AccessToken(_, ttl)
            | Self::AlerterStakeRewardsDevice(_, ttl)
            | Self::ScanSafe(_, _, ttl) => CacheRetention::Value(*ttl),
            Self::RateLimit(_, _, window) => CacheRetention::Value(window.duration()),
        }
    }
}

#[cfg(test)]
mod tests {
    use config_keys::CacheRetentionKey;
    use primitives::HOUR;

    use super::{CacheKey, CacheRetention};

    #[test]
    fn test_retention_from_config() {
        for (key, name, retention) in [
            (CacheKey::FetchTransaction("ethereum", "0x123"), "fetch:transaction:ethereum:0x123", CacheRetentionKey::ProcessedPayload),
            (CacheKey::TransactionFeeEstimates("tron"), "transactions:fee_estimates:tron", CacheRetentionKey::TransactionFeeEstimates),
            (CacheKey::FiatQuote(1, 2, "quote"), "fiat:quote:1:2:quote", CacheRetentionKey::FiatQuote),
            (CacheKey::ReferralIpCheck("1.1.1.1"), "referral:ip_check:1.1.1.1", CacheRetentionKey::IpCheck),
            (CacheKey::FiatIpCheck("1.1.1.1"), "fiat:ip_check:1.1.1.1", CacheRetentionKey::IpCheck),
        ] {
            assert_eq!(key.key(), name);
            assert_eq!(key.retention(), CacheRetention::Config(retention));
        }
    }

    #[test]
    fn test_scan_safe() {
        let key = CacheKey::ScanSafe("website", "example.com", HOUR);
        assert_eq!(key.key(), "scan:safe:website:example.com");
        assert_eq!(key.retention(), CacheRetention::Value(HOUR));
    }
}
