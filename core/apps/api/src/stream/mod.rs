mod client;
mod connections;
mod observer;
mod price_handler;
mod redis;

pub use connections::Connections;
pub use price_handler::StreamPricesConfig;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::extract::ws::{WebSocket, WebSocketUpgrade};
use axum::extract::{FromRef, State};
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::get;
use gem_tracing::info_with_fields;
use http::StatusCode;
use http_server::{ShutdownReceiver, catch_panic_layer, with_security_headers};
use services::devices::{DeviceStreamClient, DevicesClient};
use services::prices::PriceClient;

use crate::auth::device::{AuthenticatedDevice, DeviceAuth, DeviceAuthConfig, DeviceAuthScheme, SignedPath, device_auth};
use crate::error::ApiError;
use crate::routes::{json_error_net, log_failed_requests, not_found};

#[derive(Clone, Copy)]
pub struct StreamSocketConfig {
    pub max_message_bytes: usize,
    pub max_write_buffer_bytes: usize,
    pub ping_interval: Duration,
    pub missed_pongs_limit: usize,
}

pub struct StreamObserverConfig {
    pub redis_url: String,
    pub device_stream: DeviceStreamClient,
    pub socket: StreamSocketConfig,
    pub prices: StreamPricesConfig,
}

#[derive(Clone)]
pub struct StreamState {
    pub auth_config: Arc<DeviceAuthConfig>,
    pub request_limit: usize,
    pub devices: Arc<DevicesClient>,
    pub prices: Arc<PriceClient>,
    pub observer: Arc<StreamObserverConfig>,
    pub shutdown: ShutdownReceiver,
    pub connections: Connections,
}

impl FromRef<StreamState> for Arc<DevicesClient> {
    fn from_ref(state: &StreamState) -> Self {
        state.devices.clone()
    }
}

fn authenticated(state: &StreamState, scheme: DeviceAuthScheme) -> Router<StreamState> {
    let auth = DeviceAuth {
        config: state.auth_config.clone(),
        limit: state.request_limit,
        scheme,
    };
    Router::new().route("/stream", get(stream)).layer(from_fn_with_state(auth, device_auth))
}

pub fn router(state: StreamState) -> Router {
    let router = Router::new()
        .route("/health", get(health))
        .nest("/v1/devices", authenticated(&state, DeviceAuthScheme::HttpSignature))
        .nest("/v2/devices", authenticated(&state, DeviceAuthScheme::Gem(SignedPath::PathOnly))) // legacy: remove with /v2 and /v3
        .nest("/v3/devices", authenticated(&state, DeviceAuthScheme::Gem(SignedPath::PathAndQuery))) // legacy: remove with /v2 and /v3
        .fallback(not_found)
        .method_not_allowed_fallback(not_found)
        .with_state(state)
        .layer(catch_panic_layer())
        .layer(axum::middleware::map_response(json_error_net))
        .layer(axum::middleware::from_fn(log_failed_requests));
    with_security_headers(router)
}

async fn health() -> StatusCode {
    StatusCode::OK
}

async fn stream(device: AuthenticatedDevice, State(state): State<StreamState>, upgrade: WebSocketUpgrade) -> Result<Response, ApiError> {
    let version = device.version()?;
    let device_id = device.record.device.id;
    let connections = state.connections.clone();
    let config = state.observer.socket;
    Ok(upgrade
        .max_message_size(config.max_message_bytes)
        .max_frame_size(config.max_message_bytes)
        .max_write_buffer_size(config.max_write_buffer_bytes)
        .on_failed_upgrade(|error: axum::Error| info_with_fields!("websocket upgrade failed", error = error.to_string()))
        .on_upgrade(move |socket: WebSocket| {
            connections.track(async move {
                let mut observer = observer::StreamObserver::new(device_id, version, state.prices.clone(), state.observer.prices);
                client::run(&state.observer, &mut observer, socket, state.shutdown.clone()).await;
            })
        }))
}
