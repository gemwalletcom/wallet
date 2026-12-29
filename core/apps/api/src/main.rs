mod auth;
mod error;
mod metrics;
mod model;
mod request;
mod response;
mod routes;
mod state;
mod stream;
#[cfg(test)]
mod testkit;

use std::net::SocketAddr;
use std::{error::Error, str::FromStr, sync::Arc};

use ::defi::{DefiProviderClient, DefiProviderConfig};
use ::nft::{NFTProviderClient, NFTProviderConfig};
use chain_providers::ProviderFactory;
use config_keys::ConfigKey;
use gem_reqwest::NativeProvider;
use gem_tracing::info_with_fields;
use http_server::{ServeConfig, ShutdownReceiver, serve, shutdown_channel, spawn_signal_handler};
use model::APIService;
use name_resolver::{NameClient, NameProviderFactory};
use services::Services;
use settings::Settings;
use strum::IntoEnumIterator;
use swapper::okx::{OkxClientConfig, OkxProviderProxy};
use tower::Layer;
use tower_http::normalize_path::NormalizePathLayer;

use crate::auth::device::DeviceAuthConfig;
use crate::routes::devices::support::SupportImageUploadConfig;
use crate::state::{AppState, Clients};
use crate::stream::{Connections, StreamObserverConfig, StreamPricesConfig, StreamSocketConfig, StreamState, StreamTransactionsConfig};

fn device_auth_config(settings: &Settings) -> Arc<DeviceAuthConfig> {
    Arc::new(DeviceAuthConfig::new(settings.api.auth.tolerance))
}

async fn api_clients(settings: &Settings) -> Result<Clients, Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings.clone()))?;
    let cacher_client = services.cacher().await?;
    let config = services.config();

    let prices = services.prices(cacher_client.clone());
    let user_agent = gem_reqwest::service_user_agent(gem_reqwest::Service::Api, None);
    let endpoints = ProviderFactory::get_chain_endpoints(settings);
    let native_provider = Arc::new(NativeProvider::new_with_endpoints(endpoints));
    let stream_producer = services.stream_producer("api", services::no_shutdown()).await?;
    let providers = services.scan_providers(cacher_client.clone()).await?;
    let metrics = Arc::new(metrics::Metrics::new());
    let assets = services.assets();
    let ip_security = services.ip_security().await?;

    Ok(Clients {
        auth_config: device_auth_config(settings),
        access: Arc::new(services.access()),
        fiat: Arc::new(services.fiat(stream_producer.clone()).await?),
        charts: Arc::new(services.charts(cacher_client.clone())),
        config: Arc::new(services.app_config().await?),
        config_cacher: services.config(),
        names: Arc::new(NameClient::new(NameProviderFactory::new_providers(settings.name.clone()))),
        devices: Arc::new(services.devices()),
        search: Arc::new(services.search(cacher_client.clone()).await?),
        transactions: Arc::new(services.transactions()),
        address_names: Arc::new(services.address_names()),
        address_details: Arc::new(services.address_details(&user_agent)),
        wallet_configuration: Arc::new(services.wallet_configuration(cacher_client.clone(), stream_producer.clone(), &user_agent)),
        scan: Arc::new(services.scan(providers, cacher_client.clone(), metrics.clone())),
        swap: Arc::new(services.swap().await?),
        nft: Arc::new(services.nft(cacher_client.clone())),
        nft_provider: Arc::new(NFTProviderClient::new(NFTProviderConfig::from_settings(settings))),
        defi: Arc::new(services.defi()),
        defi_provider: Arc::new(DefiProviderClient::new(DefiProviderConfig::from_settings(settings))),
        price_alerts: Arc::new(services.price_alerts()),
        chain: Arc::new(services.chain(&user_agent)),
        fee_estimates: Arc::new(services.fee_estimates(assets.clone(), prices.clone(), cacher_client.clone(), &user_agent)),
        nodes_status: Arc::new(services.nodes_status(&user_agent)?),
        swapper: services.swapper(),
        markets: Arc::new(services.markets(cacher_client.clone())),
        explore: Arc::new(services.explore(cacher_client.clone()).await?),
        webhooks: Arc::new(services.webhooks(stream_producer.clone())),
        indexer: Arc::new(services.indexer(cacher_client.clone(), stream_producer.clone())),
        rewards: Arc::new(services.rewards(cacher_client.clone(), stream_producer.clone(), ip_security)),
        rewards_redemption: Arc::new(services.rewards_redemption(stream_producer.clone())),
        wallets: Arc::new(services.wallets(stream_producer.clone())),
        notifications: Arc::new(services.notifications()),
        support: Arc::new(services.support_api(cacher_client.clone())),
        support_images: Arc::new(SupportImageUploadConfig::new(
            &settings.support.types.images,
            config.get_usize(ConfigKey::SupportImageMinBytes).await?,
            config.get_usize(ConfigKey::SupportImageMaxBytes).await?,
        )?),
        near_intents: Arc::new(services.near_intents(cacher_client.clone())),
        swaps_xyz: Arc::new(services.swaps_xyz(cacher_client.clone())),
        relay: Arc::new(services.relay(cacher_client.clone())),
        bridgers: Arc::new(services.bridgers(cacher_client.clone())),
        chainflip: Arc::new(services.chainflip(cacher_client.clone())),
        okx: Arc::new(OkxProviderProxy::new(
            settings.swap.okx.url.clone(),
            OkxClientConfig {
                api_key: settings.swap.okx.key.public.clone(),
                secret_key: settings.swap.okx.key.secret.clone(),
                passphrase: settings.swap.okx.passphrase.clone(),
                project: settings.swap.okx.project.clone(),
            },
            native_provider,
        )),
        portfolio: Arc::new(services.portfolio(cacher_client, stream_producer)),
        auth: Arc::new(services.auth().await?),
        assets: Arc::new(assets),
        prices: Arc::new(prices),
        metrics,
    })
}

async fn stream_state(settings: &Settings, shutdown: ShutdownReceiver) -> Result<StreamState, Box<dyn Error + Send + Sync>> {
    let services = Services::new(Arc::new(settings.clone()))?;
    let cacher_client = services.cacher().await?;
    let config = services.config();
    Ok(StreamState {
        request_limit: settings.server.request.limit,
        auth_config: device_auth_config(settings),
        devices: Arc::new(services.devices()),
        prices: Arc::new(services.prices(cacher_client.clone())),
        transactions: Arc::new(services.transactions()),
        observer: Arc::new(StreamObserverConfig {
            redis_url: settings.redis.url.clone(),
            device_stream: services.device_stream(cacher_client).await?,
            socket: StreamSocketConfig {
                max_message_bytes: config.get_usize(ConfigKey::DeviceStreamMaxMessageBytes).await?,
                max_write_buffer_bytes: config.get_usize(ConfigKey::DeviceStreamMaxWriteBufferBytes).await?,
                ping_interval: config.get_duration(ConfigKey::DeviceStreamPingInterval).await?,
                missed_pongs_limit: config.get_usize(ConfigKey::DeviceStreamMissedPongsLimit).await?,
            },
            prices: StreamPricesConfig {
                limit: config.get_usize(ConfigKey::DeviceStreamPricesLimit).await?,
                interval: config.get_duration(ConfigKey::DeviceStreamPricesInterval).await?,
            },
            transactions: StreamTransactionsConfig {
                limit: config.get_usize(ConfigKey::DeviceStreamTransactionsLimit).await?,
                interval: config.get_duration(ConfigKey::DeviceStreamTransactionsInterval).await?,
            },
        }),
        shutdown,
        connections: Connections::default(),
        metrics: Arc::new(metrics::Metrics::new()),
    })
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error + Send + Sync>> {
    let service = match std::env::args().nth(1) {
        Some(arg) => APIService::from_str(&arg).unwrap_or_else(|_| {
            let services: Vec<_> = APIService::iter().map(|s| format!("api {}", s.as_ref())).collect();
            panic!("unknown service: {arg}\nAvailable:\n {}", services.join("\n "))
        }),
        None => APIService::Api,
    };
    let settings = Settings::new()?.with_postgres_application_name(service.as_ref())?;

    info_with_fields!("api start service", service = service.as_ref());

    let address: SocketAddr = settings.api.bind.parse().map_err(|error| format!("invalid api.bind {}: {error}", settings.api.bind))?;
    let config = ServeConfig {
        header_read_timeout: settings.server.header.timeout,
        grace: settings.api.shutdown.timeout,
    };
    let (sender, shutdown) = shutdown_channel();
    spawn_signal_handler(sender);
    match service {
        APIService::Api | APIService::Admin => {
            let clients = api_clients(&settings).await?;
            let http_metrics = clients.metrics.http().clone();
            let state = AppState(Arc::new(clients));
            let request = &settings.server.request;
            let router = if service == APIService::Admin {
                routes::admin_router(state, request, &http_metrics)
            } else {
                routes::router(state, request, &http_metrics)
            };
            serve(NormalizePathLayer::trim_trailing_slash().layer(router), address, config, shutdown).await
        }
        APIService::WebsocketStream => {
            let state = stream_state(&settings, shutdown.clone()).await?;
            let connections = state.connections.clone();
            serve(stream::router(state), address, config, shutdown).await?;
            tokio::time::timeout(settings.api.shutdown.timeout, connections.wait()).await.ok();
            Ok(())
        }
    }
}
