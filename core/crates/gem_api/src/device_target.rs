use gem_client::{ClientError, build_path_with_query};
use gem_jsonrpc::HttpMethod;
use primitives::rewards::RedemptionRequest;
use primitives::{
    AuthenticatedRequest, ChainAddress, ChartPeriod, Device, FiatQuoteType, FiatQuoteUrlRequest, MarketMetric, NFTAssetId, PortfolioAssetsRequest, PriceAlert, ReferralCode, ReportNft, ScanTransactionPayload, SupportContact,
    SupportMessageInput, WalletSubscription, WalletSubscriptionChains,
};
use serde::Serialize;

#[derive(Clone, Debug)]
pub enum GemDeviceApiBody {
    Json(Vec<u8>),
    Raw { data: Vec<u8>, content_type: String },
}

#[derive(Clone, Debug)]
pub enum GemDeviceApiTarget {
    GetDevice,
    AddDevice(Device),
    UpdateDevice(Device),
    IsDeviceRegistered,
    GetAuthNonce,

    GetSubscriptions,
    AddSubscriptions(Vec<WalletSubscription>),
    DeleteSubscriptions(Vec<WalletSubscriptionChains>),

    GetPriceAlerts {
        asset_id: Option<String>,
    },
    AddPriceAlerts(Vec<PriceAlert>),
    DeletePriceAlerts(Vec<PriceAlert>),

    GetTransactions {
        wallet_id: String,
        asset_id: Option<String>,
        from_timestamp: u64,
        limit: usize,
        offset: usize,
    },
    GetTransaction {
        wallet_id: String,
        transaction_id: String,
    },
    GetAssetsList {
        wallet_id: String,
        from_timestamp: u64,
    },
    GetWalletConfiguration {
        wallet_id: String,
    },

    ScanTransaction(ScanTransactionPayload),

    GetNftAssets {
        wallet_id: String,
    },
    GetNftAsset(NFTAssetId),
    RefreshNftAsset {
        wallet_id: String,
        asset_id: NFTAssetId,
    },
    ReportNft(ReportNft),

    GetSupportMessages {
        from_timestamp: u64,
    },
    SendSupportMessage(SupportMessageInput),
    UpdateSupportContact(SupportContact),
    SendSupportImage {
        image: Vec<u8>,
        file_name: String,
        mime_type: String,
    },

    GetRewards {
        wallet_id: String,
    },
    CreateReferral {
        wallet_id: String,
        request: AuthenticatedRequest<ReferralCode>,
    },
    UseReferralCode {
        wallet_id: String,
        request: AuthenticatedRequest<ReferralCode>,
    },
    RedeemRewards {
        wallet_id: String,
        request: AuthenticatedRequest<RedemptionRequest>,
    },

    GetNotifications {
        from_timestamp: u64,
    },
    MarkNotificationsRead {
        wallet_id: String,
    },

    GetFiatQuotes {
        wallet_id: String,
        quote_type: FiatQuoteType,
        asset_id: String,
        amount: f64,
        currency: String,
    },
    GetFiatQuoteUrl {
        wallet_id: String,
        request: FiatQuoteUrlRequest,
    },
    GetFiatTransactions {
        wallet_id: String,
    },

    GetNameRecord {
        name: String,
        chain: String,
    },
    GetAddressNames(Vec<ChainAddress>),
    GetAddressDetails(ChainAddress),

    GetPortfolio {
        wallet_id: String,
        period: ChartPeriod,
        request: PortfolioAssetsRequest,
    },

    GetExplore,
    GetExploreChart {
        metric: MarketMetric,
        period: ChartPeriod,
    },
}

impl GemDeviceApiTarget {
    pub fn method(&self) -> HttpMethod {
        match self {
            Self::GetDevice
            | Self::IsDeviceRegistered
            | Self::GetAuthNonce
            | Self::GetSubscriptions
            | Self::GetPriceAlerts { .. }
            | Self::GetTransactions { .. }
            | Self::GetTransaction { .. }
            | Self::GetAssetsList { .. }
            | Self::GetWalletConfiguration { .. }
            | Self::GetNftAssets { .. }
            | Self::GetNftAsset(_)
            | Self::GetSupportMessages { .. }
            | Self::GetRewards { .. }
            | Self::GetNotifications { .. }
            | Self::GetFiatQuotes { .. }
            | Self::GetFiatTransactions { .. }
            | Self::GetNameRecord { .. }
            | Self::GetAddressDetails(_)
            | Self::GetExplore
            | Self::GetExploreChart { .. } => HttpMethod::Get,
            Self::UpdateDevice(_) | Self::UpdateSupportContact(_) => HttpMethod::Put,
            Self::DeleteSubscriptions(_) | Self::DeletePriceAlerts(_) => HttpMethod::Delete,
            Self::AddDevice(_)
            | Self::AddSubscriptions(_)
            | Self::AddPriceAlerts(_)
            | Self::ScanTransaction(_)
            | Self::RefreshNftAsset { .. }
            | Self::ReportNft(_)
            | Self::SendSupportMessage(_)
            | Self::SendSupportImage { .. }
            | Self::CreateReferral { .. }
            | Self::UseReferralCode { .. }
            | Self::RedeemRewards { .. }
            | Self::MarkNotificationsRead { .. }
            | Self::GetFiatQuoteUrl { .. }
            | Self::GetAddressNames(_)
            | Self::GetPortfolio { .. } => HttpMethod::Post,
        }
    }

    pub fn path(&self) -> String {
        match self {
            Self::GetDevice | Self::AddDevice(_) | Self::UpdateDevice(_) => "/v1/devices".to_string(),
            Self::IsDeviceRegistered => "/v1/devices/is-registered".to_string(),
            Self::GetAuthNonce => "/v1/devices/auth/nonce".to_string(),
            Self::GetSubscriptions | Self::AddSubscriptions(_) | Self::DeleteSubscriptions(_) => "/v1/devices/subscriptions".to_string(),
            Self::GetPriceAlerts { asset_id } => build_path_with_query("/v1/devices/price-alerts", &PriceAlertsQuery { asset_id: asset_id.clone() }),
            Self::AddPriceAlerts(_) | Self::DeletePriceAlerts(_) => "/v1/devices/price-alerts".to_string(),
            Self::GetTransactions { asset_id, from_timestamp, limit, offset, .. } => build_path_with_query(
                "/v1/devices/transactions",
                &TransactionsQuery {
                    from_timestamp: *from_timestamp,
                    asset_id: asset_id.clone(),
                    limit: *limit,
                    offset: *offset,
                },
            ),
            Self::GetAssetsList { from_timestamp, .. } => format!("/v1/devices/assets?from_timestamp={from_timestamp}"),
            Self::GetWalletConfiguration { .. } => "/v1/devices/wallet-configuration".to_string(),
            Self::GetTransaction { transaction_id, .. } => format!("/v1/devices/transactions/{transaction_id}"),
            Self::ScanTransaction(_) => "/v1/devices/transactions/scan".to_string(),
            Self::GetNftAssets { .. } => "/v1/devices/nft-assets".to_string(),
            Self::GetNftAsset(asset_id) => format!("/v1/devices/nft-assets/{asset_id}"),
            Self::RefreshNftAsset { asset_id, .. } => format!("/v1/devices/nft-assets/{asset_id}/refresh"),
            Self::ReportNft(_) => "/v1/devices/nft-assets/report".to_string(),
            Self::GetSupportMessages { from_timestamp } => format!("/v1/devices/support/messages?from_timestamp={from_timestamp}"),
            Self::SendSupportMessage(_) => "/v1/devices/support/messages".to_string(),
            Self::UpdateSupportContact(_) => "/v1/devices/support/contact".to_string(),
            Self::SendSupportImage { file_name, .. } => format!("/v1/devices/support/messages/images?file_name={}", gem_encoding::percent_encode(file_name)),
            Self::GetRewards { .. } => "/v1/devices/rewards".to_string(),
            Self::CreateReferral { .. } => "/v1/devices/rewards/referrals".to_string(),
            Self::UseReferralCode { .. } => "/v1/devices/rewards/referrals/use".to_string(),
            Self::RedeemRewards { .. } => "/v1/devices/rewards/redemptions".to_string(),
            Self::GetNotifications { from_timestamp } => format!("/v1/devices/notifications?from_timestamp={from_timestamp}"),
            Self::MarkNotificationsRead { .. } => "/v1/devices/notifications/read".to_string(),
            Self::GetFiatQuotes { quote_type, asset_id, amount, currency, .. } => format!("/v1/devices/fiat/quotes/{}/{asset_id}?amount={amount}&currency={currency}", quote_type.as_ref()),
            Self::GetFiatQuoteUrl { .. } => "/v1/devices/fiat/quotes/url".to_string(),
            Self::GetFiatTransactions { .. } => "/v1/devices/fiat/transactions".to_string(),
            Self::GetNameRecord { name, chain } => format!("/v1/devices/names/{name}?chain={chain}"),
            Self::GetAddressNames(_) => "/v1/devices/address-names".to_string(),
            Self::GetAddressDetails(request) => format!("/v1/devices/addresses/{}/{}", request.chain.as_ref(), request.address),
            Self::GetExplore => "/v1/devices/explore".to_string(),
            Self::GetExploreChart { metric, period } => format!("/v1/devices/explore/charts/{}?period={}", metric.as_ref(), period.as_ref()),
            Self::GetPortfolio { period, .. } => format!("/v1/devices/portfolio?period={}", period.as_ref()),
        }
    }

    pub fn wallet_id(&self) -> Option<&str> {
        match self {
            Self::GetTransactions { wallet_id, .. }
            | Self::GetTransaction { wallet_id, .. }
            | Self::GetAssetsList { wallet_id, .. }
            | Self::GetWalletConfiguration { wallet_id }
            | Self::GetNftAssets { wallet_id }
            | Self::RefreshNftAsset { wallet_id, .. }
            | Self::GetRewards { wallet_id }
            | Self::MarkNotificationsRead { wallet_id }
            | Self::CreateReferral { wallet_id, .. }
            | Self::UseReferralCode { wallet_id, .. }
            | Self::RedeemRewards { wallet_id, .. }
            | Self::GetFiatQuotes { wallet_id, .. }
            | Self::GetFiatQuoteUrl { wallet_id, .. }
            | Self::GetFiatTransactions { wallet_id }
            | Self::GetPortfolio { wallet_id, .. } => Some(wallet_id),
            _ => None,
        }
    }

    pub fn body(&self) -> Result<Option<GemDeviceApiBody>, ClientError> {
        match self {
            Self::AddDevice(device) | Self::UpdateDevice(device) => json(device),
            Self::AddSubscriptions(subscriptions) => json(subscriptions),
            Self::DeleteSubscriptions(subscriptions) => json(subscriptions),
            Self::AddPriceAlerts(alerts) | Self::DeletePriceAlerts(alerts) => json(alerts),
            Self::ScanTransaction(payload) => json(payload),
            Self::ReportNft(report) => json(report),
            Self::SendSupportMessage(input) => json(input),
            Self::UpdateSupportContact(contact) => json(contact),
            Self::SendSupportImage { image, mime_type, .. } => Ok(Some(GemDeviceApiBody::Raw {
                data: image.clone(),
                content_type: mime_type.clone(),
            })),
            Self::CreateReferral { request, .. } | Self::UseReferralCode { request, .. } => json(request),
            Self::RedeemRewards { request, .. } => json(request),
            Self::GetFiatQuoteUrl { request, .. } => json(request),
            Self::GetAddressNames(requests) => json(requests),
            Self::GetPortfolio { request, .. } => json(request),
            _ => Ok(None),
        }
    }
}

#[derive(Serialize)]
struct PriceAlertsQuery {
    asset_id: Option<String>,
}

#[derive(Serialize)]
struct TransactionsQuery {
    from_timestamp: u64,
    asset_id: Option<String>,
    limit: usize,
    offset: usize,
}

fn json<T: Serialize>(value: &T) -> Result<Option<GemDeviceApiBody>, ClientError> {
    Ok(Some(GemDeviceApiBody::Json(serde_json::to_vec(value)?)))
}
