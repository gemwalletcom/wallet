use crate::{AuthMessage, AuthNonce, AuthPayload, Chain};

impl AuthNonce {
    pub fn mock() -> Self {
        Self {
            nonce: "nonce-1".to_string(),
            timestamp: 1734100000,
        }
    }
}

impl AuthMessage {
    pub fn mock(chain: Chain, address: &str) -> Self {
        Self {
            chain,
            address: address.to_string(),
            auth_nonce: AuthNonce::mock().nonce,
        }
    }
}

impl AuthPayload {
    pub fn mock(chain: Chain, address: &str, signature: &str) -> Self {
        Self {
            device_id: "test-device-id".to_string(),
            chain,
            address: address.to_string(),
            nonce: AuthNonce::mock().nonce,
            signature: signature.to_string(),
        }
    }
}
