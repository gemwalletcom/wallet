use strum::{AsRefStr, EnumIter};

#[derive(Debug, Clone, Copy, PartialEq, Eq, AsRefStr, EnumIter)]
#[strum(serialize_all = "camelCase")]
pub enum CacheRetentionKey {
    AddressStatus,
    AuthNonce,
    BalanceChanges,
    ChartCandles,
    ChartsHistory,
    CoinAddresses,
    FiatQuote,
    FiatRates,
    InactiveDevice,
    IpCheck,
    JobStatus,
    LastAddressStatus,
    Markets,
    NftAsset,
    NftAssetIds,
    PerpetualAddresses,
    PerpetualPriorityAddresses,
    PriceProviders,
    ProcessedPayload,
    StakeRewardsAlert,
    SwapDepositIds,
    SwapSendAddresses,
    TransactionFeeEstimates,
    TransactionStatus,
}

impl CacheRetentionKey {
    pub fn default_value(self) -> &'static str {
        match self {
            Self::AddressStatus => "1d",
            Self::AuthNonce => "5m",
            Self::BalanceChanges => "1h",
            Self::ChartCandles => "1d",
            Self::ChartsHistory => "3650d",
            Self::CoinAddresses => "7d",
            Self::FiatQuote => "15m",
            Self::FiatRates => "1d",
            Self::InactiveDevice => "30d",
            Self::IpCheck => "1d",
            Self::JobStatus => "7d",
            Self::LastAddressStatus => "365d",
            Self::Markets => "1d",
            Self::NftAsset => "1h",
            Self::NftAssetIds => "1d",
            Self::PerpetualAddresses => "30d",
            Self::PerpetualPriorityAddresses => "2h",
            Self::PriceProviders => "1m",
            Self::ProcessedPayload => "30d",
            Self::StakeRewardsAlert => "30d",
            Self::SwapDepositIds => "30d",
            Self::SwapSendAddresses => "7d",
            Self::TransactionFeeEstimates => "1825d",
            Self::TransactionStatus => "30d",
        }
    }
}
