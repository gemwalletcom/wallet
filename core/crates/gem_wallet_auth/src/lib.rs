use alloy_primitives::{eip191_hash_message, hex, keccak256};
use gem_address::standard_address;
use gem_derivation::{address_from_public_key, public_key_from_private_key};
use primitives::hex::encode_with_0x;
use primitives::{AuthMessage, AuthNonce, Chain};
use serde::Serialize;
use signer::{ED25519_PUBLIC_KEY_LENGTH, ED25519_SIGNATURE_LENGTH, SignatureScheme, Signer, SignerError, scheme_for_chain, verify_ed25519_signature};

const AUTH_PREFIX: &str = "Gem Wallet authentication: ";

pub fn is_gem_auth_message(message: &[u8]) -> bool {
    message.starts_with(AUTH_PREFIX.as_bytes())
}

pub fn auth_text(message: &AuthMessage) -> Result<String, SignerError> {
    let message = AuthMessage {
        address: standard_address(&message.address, message.chain).ok_or_else(|| SignerError::invalid_input("invalid wallet address"))?,
        ..message.clone()
    };
    Ok(format!("{AUTH_PREFIX}{}", serde_json::to_string(&message)?))
}

pub fn sign_auth_message(message: &AuthMessage, private_key: &[u8]) -> Result<String, SignerError> {
    let text = auth_text(message)?;
    let scheme = scheme_for_chain(&message.chain);
    let signature = match scheme {
        SignatureScheme::Secp256k1 => Signer::sign_ethereum_digest(eip191_hash_message(text).as_slice(), private_key)?,
        SignatureScheme::Ed25519 | SignatureScheme::Ed25519CardanoExtended => {
            let public_key = public_key_from_private_key(private_key, message.chain).map_err(SignerError::from_display)?;
            [Signer::sign_digest(scheme, text.as_bytes(), private_key)?, public_key].concat()
        }
    };
    Ok(encode_with_0x(&signature))
}

pub fn verify_auth_signature(message: &AuthMessage, signature: &str) -> bool {
    let (Ok(text), Ok(signature)) = (auth_text(message), hex::decode(signature)) else {
        return false;
    };
    signer_public_key(message.chain, &text, &signature)
        .and_then(|public_key| address_from_public_key(&public_key, message.chain).ok())
        .is_some_and(|address| standard_address(&message.address, message.chain) == Some(address))
}

fn signer_public_key(chain: Chain, text: &str, signature: &[u8]) -> Option<Vec<u8>> {
    match scheme_for_chain(&chain) {
        SignatureScheme::Secp256k1 => Signer::recover_public_key(&eip191_hash_message(text), signature).ok(),
        SignatureScheme::Ed25519 | SignatureScheme::Ed25519CardanoExtended => {
            let (signature, public_key) = signature.split_at_checked(ED25519_SIGNATURE_LENGTH)?;
            let signing_key = public_key.get(..ED25519_PUBLIC_KEY_LENGTH)?;
            verify_ed25519_signature(signing_key, text.as_bytes(), signature).then(|| public_key.to_vec())
        }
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
    let (Chain::Ethereum, Ok(text), Ok(signature)) = (chain, serde_json::to_string(&message), hex::decode(signature)) else {
        return false;
    };
    Signer::recover_ethereum_address(&keccak256(text), &signature).is_ok_and(|recovered| recovered == address)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloy_primitives::{Signature, U256};
    use gem_derivation::{derive_account_from_private_key, derive_private_key_from_mnemonic};
    use primitives::testkit::ABANDON_PHRASE;
    use primitives::testkit::signer_mock::{TEST_PRIVATE_KEY, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS, TEST_PRIVATE_KEY_LEGACY_AUTH_SIGNATURE};
    use strum::IntoEnumIterator;

    const STRANGER_PHRASE: &str = "legal winner thank year wave sausage worth useful legal winner thank yellow";

    #[test]
    fn test_the_signature_format_of_each_key_type() {
        for (chain, address, signature) in [
            (
                Chain::Ethereum,
                "0x9858EfFD232B4033E47d90003D41EC34EcaEda94",
                "0x492bcf6b21bb5aa2719269d6259c0c6d4b23de4be9e66a1f6a289304c2ff880d1e7480cb68b8873b4d349f7d0623844c256e0f8a443fbcd199c5eac3b7ef00a01c",
            ),
            (
                Chain::Solana,
                "HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk",
                "0xa382beb3310cf0fae8fe1a43a86ec5e15aaebea89bb17023a05acb709abf18e215897dadba6855702c68aca2d48b30f9d6557155f6e5bb80341855da2c6d3b01f036276246a75b9de3349ed42b15e232f6518fc20f5fcd4f1d64e81f9bd258f7",
            ),
            (
                Chain::Cardano,
                "addr1qy8ac7qqy0vtulyl7wntmsxc6wex80gvcyjy33qffrhm7sh927ysx5sftuw0dlft05dz3c7revpf7jx0xnlcjz3g69mq4afdhv",
                "0x18ed8b27ae15b3f0a5e57b09db78b252126ba7a97a8602282452b2c4ac7e552244f263356124ea5962094ee09a8c23c0efc1ddd69422ad620365ffc8a7d0e8027ea09a34aebb13c9841c71397b1cabfec5ddf950405293dee496cac2f437480a012f5dc3115b8a07981e6e50f5a671e2c6fbb26c3ffde1cd1dcaf40a7fe8f160",
            ),
        ] {
            let private_key = derive_private_key_from_mnemonic(ABANDON_PHRASE, chain).unwrap();
            assert_eq!(sign_auth_message(&AuthMessage::mock(chain, address), &private_key).unwrap(), signature, "{chain}");
        }
    }

    #[test]
    fn test_every_chain_verifies_only_its_own_wallet() {
        for chain in Chain::iter() {
            let private_key = derive_private_key_from_mnemonic(ABANDON_PHRASE, chain).unwrap();
            let stranger_key = derive_private_key_from_mnemonic(STRANGER_PHRASE, chain).unwrap();
            let message = AuthMessage::mock(chain, &derive_account_from_private_key(&private_key, chain).unwrap().address);
            let signature = sign_auth_message(&message, &private_key).unwrap();
            let other_nonce = AuthMessage {
                auth_nonce: "nonce-2".to_string(),
                ..message.clone()
            };

            assert!(verify_auth_signature(&message, &signature), "{chain}");
            assert!(!verify_auth_signature(&other_nonce, &signature), "{chain}");
            assert!(!verify_auth_signature(&message, &sign_auth_message(&message, &stranger_key).unwrap()), "{chain}");
            for other in Chain::iter().filter(|other| *other != chain) {
                assert!(!verify_auth_signature(&AuthMessage::mock(other, &message.address), &signature), "{chain} {other}");
            }
        }
    }

    #[test]
    fn test_a_changed_signature_is_refused() {
        for chain in [Chain::Ethereum, Chain::Bitcoin, Chain::Solana, Chain::Cardano] {
            let private_key = derive_private_key_from_mnemonic(ABANDON_PHRASE, chain).unwrap();
            let message = AuthMessage::mock(chain, &derive_account_from_private_key(&private_key, chain).unwrap().address);
            let signature = hex::decode(sign_auth_message(&message, &private_key).unwrap()).unwrap();

            assert!(!verify_auth_signature(&message, "signature"), "{chain}");
            assert!(!verify_auth_signature(&message, &encode_with_0x(&[signature.as_slice(), &[0]].concat())), "{chain}");
            for length in 0..signature.len() {
                assert!(!verify_auth_signature(&message, &encode_with_0x(&signature[..length])), "{chain} {length}");
            }
            for bit in 0..signature.len() * 8 {
                let mut changed = signature.clone();
                changed[bit / 8] ^= 1 << (bit % 8);
                assert!(!verify_auth_signature(&message, &encode_with_0x(&changed)), "{chain} {bit}");
            }
        }
    }

    #[test]
    fn test_an_appended_public_key_has_to_be_the_signer_and_own_the_address() {
        for chain in [Chain::Solana, Chain::Cardano] {
            let private_key = derive_private_key_from_mnemonic(ABANDON_PHRASE, chain).unwrap();
            let stranger_key = derive_private_key_from_mnemonic(STRANGER_PHRASE, chain).unwrap();
            let message = AuthMessage::mock(chain, &derive_account_from_private_key(&private_key, chain).unwrap().address);
            let owner = public_key_from_private_key(&private_key, chain).unwrap();
            let forged = hex::decode(sign_auth_message(&message, &stranger_key).unwrap()).unwrap();

            for signed_by_stranger in [ED25519_SIGNATURE_LENGTH, ED25519_SIGNATURE_LENGTH + ED25519_PUBLIC_KEY_LENGTH] {
                let forged = [&forged[..signed_by_stranger], &owner[signed_by_stranger - ED25519_SIGNATURE_LENGTH..]].concat();
                assert!(!verify_auth_signature(&message, &encode_with_0x(&forged)), "{chain} {signed_by_stranger}");
            }
        }
    }

    #[test]
    fn test_an_address_kept_in_an_older_spelling_is_verified() {
        let private_key = [[0; 31].as_slice(), &[0x22]].concat();
        let older = AuthMessage::mock(Chain::Aptos, "0xdc4a9af7d0b8e5811bf326bf49c44f8685d4ee5b4fd3606e06987c5056f61bb");
        let current = AuthMessage::mock(Chain::Aptos, "0x0dc4a9af7d0b8e5811bf326bf49c44f8685d4ee5b4fd3606e06987c5056f61bb");

        for (signed, stored) in [(&older, &older), (&older, &current), (&current, &older)] {
            assert!(verify_auth_signature(stored, &sign_auth_message(signed, &private_key).unwrap()), "{} {}", signed.address, stored.address);
        }
    }

    #[test]
    fn test_verify_auth_signature_requires_the_personal_sign_prefix() {
        let message = AuthMessage::mock(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
        let digest = keccak256(auth_text(&message).unwrap());
        let signature = Signer::sign_ethereum_digest(digest.as_slice(), &TEST_PRIVATE_KEY).unwrap();

        assert!(!verify_auth_signature(&message, &encode_with_0x(&signature)));
    }

    #[test]
    fn test_verify_auth_signature_rejects_high_s_encoding() {
        let message = AuthMessage::mock(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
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
        let signature = TEST_PRIVATE_KEY_LEGACY_AUTH_SIGNATURE;
        let nonce = AuthNonce::mock();
        let other_nonce = AuthNonce {
            nonce: "nonce-2".to_string(),
            ..AuthNonce::mock()
        };
        let other_timestamp = AuthNonce {
            timestamp: nonce.timestamp + 1,
            ..AuthNonce::mock()
        };
        let text = serde_json::to_string(&LegacyAuthMessage {
            chain: Chain::SmartChain,
            address,
            auth_nonce: &nonce,
        })
        .unwrap();
        let other_chain = encode_with_0x(&Signer::sign_ethereum_digest(keccak256(text).as_slice(), &TEST_PRIVATE_KEY).unwrap());

        assert!(verify_legacy_auth_signature(Chain::Ethereum, address, &nonce, signature));
        for (chain, address, nonce, signature) in [
            (Chain::Ethereum, address, &other_nonce, signature),
            (Chain::Ethereum, address, &other_timestamp, signature),
            (Chain::Ethereum, "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7", &nonce, signature),
            (Chain::SmartChain, address, &nonce, signature),
            (Chain::SmartChain, address, &nonce, &other_chain),
            (Chain::Ethereum, address, &nonce, ""),
            (Chain::Ethereum, address, &nonce, "0x"),
            (Chain::Ethereum, address, &nonce, &signature[..130]),
            (Chain::Ethereum, address, &nonce, &format!("{signature}00")),
        ] {
            assert!(!verify_legacy_auth_signature(chain, address, nonce, signature), "{chain} {address} {nonce:?} {signature}");
        }
    }

    #[test]
    fn test_current_and_legacy_signatures_are_not_interchangeable() {
        let message = AuthMessage::mock(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS);
        let current = sign_auth_message(&message, &TEST_PRIVATE_KEY).unwrap();

        assert!(!verify_auth_signature(&message, TEST_PRIVATE_KEY_LEGACY_AUTH_SIGNATURE));
        assert!(!verify_legacy_auth_signature(message.chain, &message.address, &AuthNonce::mock(), &current));
    }

    #[test]
    fn test_is_gem_auth_message() {
        let text = auth_text(&AuthMessage::mock(Chain::Ethereum, TEST_PRIVATE_KEY_ETHEREUM_ADDRESS)).unwrap();

        assert_eq!(text, format!(r#"Gem Wallet authentication: {{"chain":"ethereum","address":"{TEST_PRIVATE_KEY_ETHEREUM_ADDRESS}","authNonce":"nonce-1"}}"#));
        assert!(is_gem_auth_message(text.as_bytes()));
        assert!(!is_gem_auth_message(b"Sign in to the dapp"));
        assert!(!is_gem_auth_message(br#"{"chain":"ethereum","address":"0x1","authNonce":"1"}"#));
    }
}
