use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts};
use gem_auth::{verify_auth_signature, verify_legacy_auth_signature};
use http::request::Parts;
use primitives::{AuthMessage, AuthenticatedRequest, ChainType};
use serde::de::DeserializeOwned;
use services::auth::AuthClient;

use super::json::json_body;
use super::verified;
use crate::error::ApiError;

pub struct WalletSigned<T> {
    pub address: String,
    pub data: T,
}

impl<T, S> FromRequestParts<S> for WalletSigned<T>
where
    T: DeserializeOwned + Send,
    S: Send + Sync,
    Arc<AuthClient>: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let body: AuthenticatedRequest<T> = json_body(parts)?;
        let request = verified(parts)?;
        if body.auth.device_id != request.device_id {
            return Err(ApiError::bad_request("Wallet signature device mismatch"));
        }
        let auth_nonce = Arc::<AuthClient>::from_ref(state)
            .consume_auth_nonce(&body.auth.device_id, &body.auth.nonce)
            .await
            .map_err(|_| ApiError::unauthorized("Invalid nonce"))?;
        let auth_message = AuthMessage {
            chain: body.auth.chain,
            address: body.auth.address.clone(),
            auth_nonce: auth_nonce.nonce.clone(),
        };
        let is_signed = verify_auth_signature(&auth_message, &body.auth.signature) || verify_legacy_auth_signature(body.auth.chain, &body.auth.address, &auth_nonce, &body.auth.signature);
        if auth_message.chain.chain_type() != ChainType::Ethereum || !is_signed {
            return Err(ApiError::unauthorized("Invalid signature"));
        }
        Ok(Self { address: body.auth.address, data: body.data })
    }
}
