use alloy_primitives::{eip191_hash_message, hex, keccak256};
use gem_encoding::decode_base58;
use primitives::hex::encode_with_0x;
use primitives::{AuthMessage, AuthNonce, Chain, ChainType};
use serde::Serialize;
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LegacyAuthMessage<'a> {
    chain: Chain,
    address: &'a str,
    auth_nonce: &'a AuthNonce,
}

// TODO: Remove in the future (X531 in docs/TODO.md). Kept for backward compatibility: apps up to 2.114.117 sign referrals in this format.
pub fn verify_legacy_auth_signature(chain: Chain, address: &str, auth_nonce: &AuthNonce, signature: &str) -> bool {
    let message = LegacyAuthMessage { chain, address, auth_nonce };
    let (ChainType::Ethereum, Ok(text), Ok(signature)) = (chain.chain_type(), serde_json::to_string(&message), hex::decode(signature)) else {
        return false;
    };
    Signer::recover_ethereum_address(&keccak256(text), &signature).is_ok_and(|recovered| recovered == address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::{Signature, U256};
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
    fn test_verify_legacy_auth_signature() {
        let address = TEST_PRIVATE_KEY_ETHEREUM_ADDRESS;
        let nonce = AuthNonce {
            nonce: "nonce-1".to_string(),
            timestamp: 1734100000,
        };
        let signed_by_2_114_117 = "0xd4f8bf8d4ba574770d6b19d334f07039e8461b9e833d72c152e87879c35bb3e13fbd1f61b40478b8711ba24e93c8ce516ab9e5b37ac7b23e59e5877768c197781b";
        let other_nonce = AuthNonce {
            nonce: "nonce-2".to_string(),
            timestamp: nonce.timestamp,
        };
        let other_timestamp = AuthNonce { timestamp: 1734100001, ..nonce.clone() };

        assert!(verify_legacy_auth_signature(Chain::Ethereum, address, &nonce, signed_by_2_114_117));
        for (chain, address, nonce, signature) in [
            (Chain::Ethereum, address, &other_nonce, signed_by_2_114_117),
            (Chain::Ethereum, address, &other_timestamp, signed_by_2_114_117),
            (Chain::Ethereum, "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7", &nonce, signed_by_2_114_117),
            (Chain::SmartChain, address, &nonce, signed_by_2_114_117),
            (Chain::HyperCore, address, &nonce, signed_by_2_114_117),
            (Chain::Ethereum, address, &nonce, ""),
            (Chain::Ethereum, address, &nonce, "0x"),
            (Chain::Ethereum, address, &nonce, &signed_by_2_114_117[..130]),
            (Chain::Ethereum, address, &nonce, &format!("{signed_by_2_114_117}00")),
        ] {
            assert!(!verify_legacy_auth_signature(chain, address, nonce, signature), "{chain} {address} {nonce:?} {signature}");
        }
    }

    #[test]
    fn test_current_and_legacy_signatures_are_not_interchangeable() {
        let message = auth_message(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
        let nonce = AuthNonce {
            nonce: message.auth_nonce.clone(),
            timestamp: 1734100000,
        };
        let text = serde_json::to_string(&LegacyAuthMessage {
            chain: message.chain,
            address: &message.address,
            auth_nonce: &nonce,
        })
        .unwrap();
        let legacy = encode_with_0x(&Signer::sign_ethereum_digest(keccak256(text).as_slice(), &TEST_PRIVATE_KEY).unwrap());
        let current = sign_auth_message(&message, &TEST_PRIVATE_KEY).unwrap();

        assert!(verify_legacy_auth_signature(message.chain, &message.address, &nonce, &legacy));
        assert!(!verify_auth_signature(&message, &legacy));
        assert!(!verify_legacy_auth_signature(message.chain, &message.address, &nonce, &current));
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
