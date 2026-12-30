mod addresses;
mod assets;
mod auth;
mod device;
mod explore;
mod fiat;
mod names;
mod nft;
mod notifications;
mod portfolio;
mod price_alerts;
mod rewards;
mod scan;
mod subscriptions;
pub mod support;
mod transactions;
mod wallet_configuration;

use axum::Router;
use axum::middleware::from_fn_with_state;
use axum::routing::{get, post, put};

use crate::auth::device::{DeviceAuth, DeviceAuthScheme, SignedPath, device_auth};
use crate::state::AppState;

fn authenticated(router: Router<AppState>, state: &AppState, limit: usize, scheme: DeviceAuthScheme) -> Router<AppState> {
    let auth = DeviceAuth {
        config: state.0.auth_config.clone(),
        limit,
        scheme,
    };
    router.layer(from_fn_with_state(auth, device_auth))
}

pub fn v1_router(state: &AppState, limit: usize) -> Router<AppState> {
    device_router(state, limit, DeviceAuthScheme::HttpSignature)
}

// legacy: remove with /v2 and /v3
pub fn v3_router(state: &AppState, limit: usize) -> Router<AppState> {
    device_router(state, limit, DeviceAuthScheme::Gem(SignedPath::PathAndQuery))
}

fn device_router(state: &AppState, limit: usize, scheme: DeviceAuthScheme) -> Router<AppState> {
    let routes = Router::new()
        .route("/", post(device::register).get(device::get_device).put(device::update))
        .route("/is-registered", get(device::is_registered))
        .route("/auth/nonce", get(auth::get_nonce))
        .route("/assets", get(assets::get_assets))
        .route("/explore", get(explore::get_explore))
        .route("/explore/charts/{metric}", get(explore::get_explore_chart))
        .route("/transactions", get(transactions::get_transactions))
        .route("/transactions/{id}", get(transactions::get_transaction_by_wallet))
        .route("/transactions/scan", post(scan::scan_transaction))
        .route("/address-names", post(addresses::get_address_names))
        .route("/addresses/{chain}/{address}", get(addresses::get_address_details))
        .route("/nft-assets", get(nft::get_nft_assets))
        .route("/nft-assets/report", post(nft::report_nft))
        .route("/nft-assets/{asset_id}", get(nft::get_nft_asset))
        .route("/nft-assets/{asset_id}/refresh", post(nft::refresh_nft_asset))
        .route("/rewards", get(rewards::get_rewards))
        .route("/rewards/referrals", post(rewards::create_referral))
        .route("/rewards/referrals/use", post(rewards::use_referral_code))
        .route("/rewards/redemptions", post(rewards::redeem))
        .route("/names/{name}", get(names::get_name))
        .route("/wallet-configuration", get(wallet_configuration::get_wallet_configuration))
        .route("/notifications", get(notifications::get_notifications))
        .route("/notifications/read", post(notifications::mark_read))
        .route("/subscriptions", get(subscriptions::get_subscriptions).post(subscriptions::add_subscriptions).delete(subscriptions::delete_subscriptions))
        .route("/price-alerts", get(price_alerts::get_price_alerts).post(price_alerts::add_price_alerts).delete(price_alerts::delete_price_alerts))
        .route("/fiat/transactions", get(fiat::get_fiat_transactions))
        .route("/fiat/quotes/{quote_type}/{asset_id}", get(fiat::get_fiat_quotes))
        .route("/fiat/quotes/{quote_id}/url", get(fiat::get_fiat_quote_url))
        .route("/fiat/quotes/url", post(fiat::create_fiat_quote_url))
        .route("/portfolio", post(portfolio::get_wallet_portfolio))
        .route("/portfolio/assets", post(portfolio::get_portfolio_assets))
        .route("/support/messages", get(support::get_messages).post(support::post_message))
        .route("/support/contact", put(support::put_contact));
    let images = Router::new().route("/support/messages/images", post(support::post_image));
    authenticated(routes, state, limit, scheme).merge(authenticated(images, state, state.0.support_images.max_bytes, scheme))
}

// legacy: remove with /v2 and /v3
pub fn v2_router(state: &AppState, limit: usize) -> Router<AppState> {
    let routes = Router::new()
        .route("/", post(device::register).get(device::get_device).put(device::update))
        .route("/is_registered", get(device::is_registered))
        .route("/push-notification", post(device::send_push_notification))
        .route("/auth/nonce", get(auth::get_nonce))
        .route("/assets", get(assets::get_assets))
        .route("/transactions", get(transactions::get_transactions))
        .route("/transactions/{id}", get(transactions::get_transaction_by_wallet))
        .route("/address_names", post(addresses::get_address_names))
        .route("/addresses/{chain}/{address}", get(addresses::get_address_details))
        .route("/nft_assets", get(nft::get_nft_assets))
        .route("/nft_assets/{asset_id}", get(nft::get_nft_asset))
        .route("/nft_assets/{asset_id}/refresh", post(nft::refresh_nft_asset))
        .route("/nft/report", post(nft::report_nft))
        .route("/defi/positions", get(assets::get_defi_positions))
        .route("/rewards", get(rewards::get_rewards))
        .route("/rewards/redemptions/{code}", get(rewards::get_redemption_option))
        .route("/rewards/referrals/create", post(rewards::create_referral))
        .route("/rewards/referrals/use", post(rewards::use_referral_code))
        .route("/rewards/redeem", post(rewards::redeem))
        .route("/name/resolve/{name}", get(names::get_name))
        .route("/scan/transaction", post(scan::scan_transaction))
        .route("/wallet_configuration", get(wallet_configuration::get_wallet_configuration))
        .route("/notifications", get(notifications::get_notifications))
        .route("/notifications/read", post(notifications::mark_read))
        .route("/subscriptions", get(subscriptions::get_subscriptions).post(subscriptions::add_subscriptions).delete(subscriptions::delete_subscriptions))
        .route("/price_alerts", get(price_alerts::get_price_alerts).post(price_alerts::add_price_alerts).delete(price_alerts::delete_price_alerts))
        .route("/fiat/transactions", get(fiat::get_fiat_transactions))
        .route("/fiat/assets/{quote_type}", get(fiat::get_fiat_assets))
        .route("/fiat/quotes/{quote_type}/{asset_id}", get(fiat::get_fiat_quotes))
        .route("/fiat/quotes/{quote_id}/url", get(fiat::get_fiat_quote_url))
        .route("/portfolio/assets", post(portfolio::get_portfolio_assets))
        .route("/support/messages", get(support::get_messages).post(support::post_message));
    let images = Router::new().route("/support/messages/images", post(support::post_image));
    let scheme = DeviceAuthScheme::Gem(SignedPath::PathOnly);
    authenticated(routes, state, limit, scheme).merge(authenticated(images, state, state.0.support_images.max_bytes, scheme))
}
