use alloy_primitives::{eip191_hash_message, hex};
use gem_encoding::decode_base58;
use primitives::hex::encode_with_0x;
use primitives::{AuthMessage, Chain, ChainType};
use signer::{SignatureScheme, Signer, SignerError};

use crate::device_signature::verify_ed25519_signature;

const AUTH_PREFIX: &str = "Gem Wallet authentication: ";

enum AuthScheme {
    Ethereum,
    Solana,
}

fn auth_scheme(chain: Chain) -> Option<AuthScheme> {
    match chain.chain_type() {
        ChainType::Ethereum | ChainType::HyperCore => Some(AuthScheme::Ethereum),
        ChainType::Solana => Some(AuthScheme::Solana),
        ChainType::Bitcoin
        | ChainType::Cosmos
        | ChainType::Ton
        | ChainType::Tron
        | ChainType::Aptos
        | ChainType::Sui
        | ChainType::Xrp
        | ChainType::Near
        | ChainType::Stellar
        | ChainType::Algorand
        | ChainType::Polkadot
        | ChainType::Cardano => None,
    }
}

pub fn is_auth_supported(chain: Chain) -> bool {
    auth_scheme(chain).is_some()
}

pub fn is_gem_auth_message(message: &[u8]) -> bool {
    message.starts_with(AUTH_PREFIX.as_bytes())
}

pub fn auth_text(message: &AuthMessage) -> Result<String, serde_json::Error> {
    Ok(format!("{AUTH_PREFIX}{}", serde_json::to_string(message)?))
}

pub fn sign_auth_message(message: &AuthMessage, private_key: &[u8]) -> Result<String, SignerError> {
    let text = auth_text(message)?;
    let signature = match auth_scheme(message.chain) {
        Some(AuthScheme::Ethereum) => Signer::sign_ethereum_digest(eip191_hash_message(text).as_slice(), private_key)?,
        Some(AuthScheme::Solana) => Signer::sign_digest(SignatureScheme::Ed25519, text.as_bytes(), private_key)?,
        None => return Err(SignerError::invalid_input("chain does not support authentication")),
    };
    Ok(encode_with_0x(&signature))
}

pub fn verify_auth_signature(message: &AuthMessage, signature: &str) -> bool {
    let (Ok(text), Ok(signature)) = (auth_text(message), hex::decode(signature)) else {
        return false;
    };
    match auth_scheme(message.chain) {
        Some(AuthScheme::Ethereum) => Signer::recover_ethereum_address(&eip191_hash_message(text), &signature).is_ok_and(|address| address == message.address),
        Some(AuthScheme::Solana) => decode_base58(&message.address).is_ok_and(|public_key| verify_ed25519_signature(&public_key, text.as_bytes(), &signature)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::{Signature, U256, keccak256};
    use primitives::testkit::signer_mock::{TEST_PRIVATE_KEY, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, TEST_PRIVATE_KEY_SOLANA_ADDRESS, TEST_SOLANA_SENDER};

    fn auth_message(chain: Chain, address: &str) -> AuthMessage {
        AuthMessage {
            chain,
            address: address.to_string(),
            auth_nonce: "nonce-1".to_string(),
        }
    }

    #[test]
    fn test_verify_auth_signature() {
        for (chain, address, stranger) in [
            (Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7"),
            (Chain::SmartChain, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, "invalid"),
            (Chain::HyperCore, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, ""),
            (Chain::Solana, TEST_PRIVATE_KEY_SOLANA_ADDRESS, TEST_SOLANA_SENDER),
            (Chain::Solana, TEST_PRIVATE_KEY_SOLANA_ADDRESS, "invalid"),
        ] {
            let message = auth_message(chain, address);
            let signature = sign_auth_message(&message, &TEST_PRIVATE_KEY).unwrap();
            let other_nonce = AuthMessage {
                auth_nonce: "nonce-2".to_string(),
                ..message.clone()
            };

            assert!(is_auth_supported(chain));
            assert!(verify_auth_signature(&message, &signature), "{chain}");
            assert!(!verify_auth_signature(&other_nonce, &signature), "{chain}");
            assert!(!verify_auth_signature(&auth_message(chain, stranger), &signature), "{chain}");
            for invalid in ["", "0x", "signature", &format!("{signature}00")] {
                assert!(!verify_auth_signature(&message, invalid), "{chain} {invalid}");
            }
        }
    }

    #[test]
    fn test_a_chain_without_a_scheme_is_not_signed_or_verified() {
        let message = auth_message(Chain::Bitcoin, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
        let signature = sign_auth_message(&auth_message(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS), &TEST_PRIVATE_KEY).unwrap();

        assert!(!is_auth_supported(Chain::Bitcoin));
        assert!(sign_auth_message(&message, &TEST_PRIVATE_KEY).is_err());
        assert!(!verify_auth_signature(&message, &signature));
    }

    #[test]
    fn test_verify_auth_signature_requires_the_personal_sign_prefix() {
        let message = auth_message(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
        let digest = keccak256(auth_text(&message).unwrap());
        let signature = Signer::sign_ethereum_digest(digest.as_slice(), &TEST_PRIVATE_KEY).unwrap();

        assert!(!verify_auth_signature(&message, &encode_with_0x(&signature)));
    }

    #[test]
    fn test_verify_auth_signature_rejects_high_s_encoding() {
        let message = auth_message(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
        let signature = hex::decode(sign_auth_message(&message, &TEST_PRIVATE_KEY).unwrap()).unwrap();
        let signature = Signature::try_from(signature.as_slice()).unwrap();
        let order = U256::from_be_slice(&hex::decode("fffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141").unwrap());
        let forged = Signature::new(signature.r(), order - signature.s(), !signature.v());

        assert!(verify_auth_signature(&message, &encode_with_0x(&signature.as_bytes())));
        assert!(!verify_auth_signature(&message, &encode_with_0x(&forged.as_bytes())));
    }

    #[test]
    fn test_is_gem_auth_message() {
        let text = auth_text(&auth_message(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS)).unwrap();

        assert_eq!(text, format!(r#"Gem Wallet authentication: {{"chain":"ethereum","address":"{TEST_PRIVATE_KEY_ETHEREUM_ADDRESS}","authNonce":"nonce-1"}}"#));
        assert!(is_gem_auth_message(text.as_bytes()));
        assert!(!is_gem_auth_message(b"Sign in to the dapp"));
        assert!(!is_gem_auth_message(br#"{"chain":"ethereum","address":"0x1","authNonce":"1"}"#));
    }
}
