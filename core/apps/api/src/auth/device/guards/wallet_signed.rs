use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts};
use gem_wallet_auth::{verify_auth_signature, verify_legacy_auth_signature};
use http::request::Parts;
use primitives::{AuthMessage, AuthNonce, AuthPayload, AuthenticatedRequest, ChainType};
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
        if !is_wallet_signed(&body.auth, &auth_nonce) {
            return Err(ApiError::unauthorized("Invalid signature"));
        }
        Ok(Self { address: body.auth.address, data: body.data })
    }
}

fn is_wallet_signed(auth: &AuthPayload, auth_nonce: &AuthNonce) -> bool {
    let message = AuthMessage {
        chain: auth.chain,
        address: auth.address.clone(),
        auth_nonce: auth_nonce.nonce.clone(),
    };
    auth.chain.chain_type() == ChainType::Ethereum && (verify_auth_signature(&message, &auth.signature) || verify_legacy_auth_signature(auth.chain, &auth.address, auth_nonce, &auth.signature))
}

#[cfg(test)]
mod tests {
    use gem_wallet_auth::sign_auth_message;
    use primitives::Chain;
    use primitives::testkit::signer_mock::{TEST_EVM_RECIPIENT, TEST_PRIVATE_KEY, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, TEST_PRIVATE_KEY_LEGACY_AUTH_SIGNATURE, TEST_PRIVATE_KEY_SOLANA_ADDRESS};

    use super::*;

    #[test]
    fn test_is_wallet_signed() {
        let other_nonce = AuthNonce {
            nonce: "nonce-2".to_string(),
            ..AuthNonce::mock()
        };

        for (chain, address, is_signed) in [
            (Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, true),
            (Chain::SmartChain, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, true),
            (Chain::Ethereum, TEST_EVM_RECIPIENT, false),
            (Chain::HyperCore, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, false),
            (Chain::Solana, TEST_PRIVATE_KEY_SOLANA_ADDRESS, false),
        ] {
            let signature = sign_auth_message(&AuthMessage::mock(chain, address), &TEST_PRIVATE_KEY).unwrap();
            let auth = AuthPayload::mock(chain, address, &signature);
            assert_eq!(is_wallet_signed(&auth, &AuthNonce::mock()), is_signed, "{chain} {address}");
            assert!(!is_wallet_signed(&auth, &other_nonce), "{chain} {address}");
        }

        let legacy = AuthPayload::mock(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, TEST_PRIVATE_KEY_LEGACY_AUTH_SIGNATURE);
        assert!(is_wallet_signed(&legacy, &AuthNonce::mock()));
        assert!(!is_wallet_signed(&legacy, &other_nonce));
    }
}
