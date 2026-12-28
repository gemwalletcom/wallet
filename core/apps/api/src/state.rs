use std::sync::Arc;

use ::defi::DefiProviderClient;
use ::nft::NFTProviderClient;
use axum::extract::FromRef;
use name_resolver::NameClient;
use services::ConfigCacher;
use services::access::AccessClient;
use services::app::ConfigClient;
use services::assets::{AssetsClient, SearchClient};
use services::auth::AuthClient;
use services::chain::{ChainClient, FeeEstimatesClient, NodesStatusClient};
use services::defi::DefiClient;
use services::devices::{DevicesClient, WalletConfigurationClient, WalletsClient};
use services::explore::ExploreClient;
use services::fiat::FiatClient;
use services::indexer::IndexerClient;
use services::nft::NFTClient;
use services::notifications::NotificationsClient;
use services::portfolio::PortfolioClient;
use services::prices::{ChartClient, MarketsClient, PriceAlertClient, PriceClient};
use services::rewards::{RewardsClient, RewardsRedemptionClient};
use services::security::ScanClient;
use services::support::SupportApiClient;
use services::swap::{BridgersProxyClient, ChainflipProxyClient, NearIntentsProxyClient, RelayProxyClient, SwapClient, SwapsXyzProxyClient};
use services::transactions::{AddressDetailsClient, AddressNamesClient, TransactionsClient};
use services::webhooks::WebhooksClient;
use swapper::RpcClient;
use swapper::okx::OkxProviderProxy;
use swapper::swapper::GemSwapper;

use crate::auth::device::DeviceAuthConfig;
use crate::metrics::Metrics;
use crate::routes::devices::support::SupportImageUploadConfig;

#[derive(Clone)]
pub struct AppState(pub Arc<Clients>);

macro_rules! state_clients {
    ($($field:ident: $client:ty),* $(,)?) => {
        pub struct Clients {
            $(pub $field: Arc<$client>,)*
        }

        $(
            impl FromRef<AppState> for Arc<$client> {
                fn from_ref(state: &AppState) -> Self {
                    state.0.$field.clone()
                }
            }
        )*
    };
}

state_clients! {
    metrics: Metrics,
    auth_config: DeviceAuthConfig,
    access: AccessClient,
    fiat: FiatClient,
    prices: PriceClient,
    charts: ChartClient,
    config: ConfigClient,
    config_cacher: ConfigCacher,
    names: NameClient,
    devices: DevicesClient,
    assets: AssetsClient,
    search: SearchClient,
    transactions: TransactionsClient,
    address_names: AddressNamesClient,
    address_details: AddressDetailsClient,
    wallet_configuration: WalletConfigurationClient,
    scan: ScanClient,
    swap: SwapClient,
    nft: NFTClient,
    nft_provider: NFTProviderClient,
    defi: DefiClient,
    defi_provider: DefiProviderClient,
    price_alerts: PriceAlertClient,
    chain: ChainClient,
    fee_estimates: FeeEstimatesClient,
    nodes_status: NodesStatusClient,
    swapper: GemSwapper,
    markets: MarketsClient,
    explore: ExploreClient,
    webhooks: WebhooksClient,
    indexer: IndexerClient,
    rewards: RewardsClient,
    rewards_redemption: RewardsRedemptionClient,
    wallets: WalletsClient,
    notifications: NotificationsClient,
    support: SupportApiClient,
    support_images: SupportImageUploadConfig,
    near_intents: NearIntentsProxyClient,
    swaps_xyz: SwapsXyzProxyClient,
    relay: RelayProxyClient,
    bridgers: BridgersProxyClient,
    chainflip: ChainflipProxyClient,
    okx: OkxProviderProxy<RpcClient>,
    portfolio: PortfolioClient,
    auth: AuthClient,
}
