use gem_auth::{is_auth_supported, verify_auth_signature};
use primitives::{AuthMessage, RequestError};

pub fn verify_wallet_signature(message: &AuthMessage, signature: Option<&str>) -> Result<(), RequestError> {
    if is_auth_supported(message.chain) && !signature.is_some_and(|signature| verify_auth_signature(message, signature)) {
        return Err(RequestError::Forbidden);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_auth::sign_auth_message;
    use primitives::Chain;
    use primitives::testkit::signer_mock::{TEST_PRIVATE_KEY, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, TEST_PRIVATE_KEY_SOLANA_ADDRESS};

    #[test]
    fn test_verify_wallet_signature() {
        let message = |chain, address: &str, nonce: &str| AuthMessage {
            chain,
            address: address.to_string(),
            auth_nonce: nonce.to_string(),
        };

        for (chain, address) in [(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS), (Chain::Solana, TEST_PRIVATE_KEY_SOLANA_ADDRESS)] {
            let signature = sign_auth_message(&message(chain, address, "quote-1"), &TEST_PRIVATE_KEY).unwrap();

            assert_eq!(verify_wallet_signature(&message(chain, address, "quote-1"), Some(&signature)), Ok(()));
            assert_eq!(verify_wallet_signature(&message(chain, address, "quote-2"), Some(&signature)), Err(RequestError::Forbidden));
            assert_eq!(verify_wallet_signature(&message(chain, address, "quote-1"), None), Err(RequestError::Forbidden));
        }
        assert_eq!(verify_wallet_signature(&message(Chain::Bitcoin, "", "quote-1"), None), Ok(()));
    }
}
