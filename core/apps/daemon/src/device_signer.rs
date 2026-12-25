use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::routing::post;
use axum::{Json, Router};
use gem_auth::sign_device_request;
use http::StatusCode;
use http_server::ErrorBody;
use primitives::{HexError, decode_hex_array, unix_timestamp};
use serde::Deserialize;

type PrivateKey = Arc<[u8]>;

#[derive(Deserialize)]
struct SignQuery {
    method: String,
    path: String,
    wallet_id: Option<String>,
}

pub fn router(private_key: &str) -> Result<Router, HexError> {
    let private_key: PrivateKey = Arc::new(decode_hex_array::<32>(private_key)?);
    Ok(Router::new().route("/sign", post(sign)).with_state(private_key))
}

async fn sign(State(private_key): State<PrivateKey>, Query(query): Query<SignQuery>, body: Bytes) -> Result<Json<HashMap<String, String>>, ErrorBody> {
    sign_device_request(&private_key, &query.method, &query.path, query.wallet_id.as_deref(), &body, unix_timestamp())
        .map(Json)
        .map_err(|error| ErrorBody::new(StatusCode::BAD_REQUEST, error))
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use gem_auth::{DeviceSignature, device_body_hash};
    use http::Request;
    use http_body_util::BodyExt;
    use primitives::hex;
    use serde_json::Value;
    use tower::ServiceExt;

    use super::*;

    const PRIVATE_KEY: &str = "0101010101010101010101010101010101010101010101010101010101010101";
    const BODY: &str = r#"{"limit":5}"#;

    async fn signed(target: &str) -> (StatusCode, Value) {
        let response = router(PRIVATE_KEY).unwrap().oneshot(Request::post(target).body(Body::from(BODY)).unwrap()).await.unwrap();
        let status = response.status();
        (status, serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap_or_default())
    }

    #[tokio::test]
    async fn test_sign() {
        let (status, headers) = signed("/sign?method=POST&path=/v1/devices/transactions%3Fasset_id%3Dnear%26limit%3D5&wallet_id=view_near_alice.near").await;
        let signature = DeviceSignature::from_fields(|name| headers[name].as_str()).unwrap();

        assert_eq!(status, StatusCode::OK);
        assert_eq!(signature.wallet_id.as_deref(), Some("view_near_alice.near"));
        assert_eq!(hex::encode(signature.body_sha256), device_body_hash(BODY.as_bytes()));
        assert!(unix_timestamp().abs_diff(signature.created) <= 5);
        assert!(signature.verify("POST", "/v1/devices/transactions", Some("asset_id=near&limit=5")));

        let (_, headers) = signed("/sign?method=PUT&path=/v1/devices").await;
        let signature = DeviceSignature::from_fields(|name| headers[name].as_str()).unwrap();

        assert_eq!(signature.wallet_id, None);
        assert!(signature.verify("PUT", "/v1/devices", None));
    }

    #[tokio::test]
    async fn test_sign_rejects_invalid_requests() {
        assert_eq!(signed("/sign?method=GET").await.0, StatusCode::BAD_REQUEST);
        assert_eq!(signed("/sign?method=GET&path=/v1/devices%0A").await.0, StatusCode::BAD_REQUEST);
        assert!(router("").is_err());
        assert!(router("0101").is_err());
    }
}
