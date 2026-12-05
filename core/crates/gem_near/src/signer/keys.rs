use gem_encoding::encode_base58;
use gem_hash::sha3::sha3_256;
use primitives::SignerError;
use signer::{ED25519_KEY_TYPE, Ed25519KeyPair, MlDsa65KeyPair};
use zeroize::Zeroizing;

use crate::constants::{ED25519_KEY_PREFIX, ML_DSA_65_KEY_HASH_PREFIX};

const ML_DSA_65_KEY_TYPE: u8 = 2;
const ML_DSA_65_SEED_DOMAIN: &[u8] = b"gemwallet:near:ml-dsa-65-seed:v1";
const ML_DSA_65_KEY_HASH_DOMAIN: &[u8] = b"near:ml-dsa-65-pubkey-hash:v1";

pub(super) enum NearPublicKey {
    Ed25519([u8; 32]),
    MlDsa65(Vec<u8>),
}

impl NearPublicKey {
    pub(super) fn encode(&self, buffer: &mut Vec<u8>) {
        match self {
            Self::Ed25519(bytes) => {
                buffer.push(ED25519_KEY_TYPE);
                buffer.extend_from_slice(bytes);
            }
            Self::MlDsa65(bytes) => {
                buffer.push(ML_DSA_65_KEY_TYPE);
                buffer.extend_from_slice(bytes);
            }
        }
    }

    pub(super) fn access_key(&self) -> String {
        match self {
            Self::Ed25519(bytes) => format!("{ED25519_KEY_PREFIX}{}", encode_base58(bytes)),
            Self::MlDsa65(bytes) => format!("{ML_DSA_65_KEY_HASH_PREFIX}{}", encode_base58(sha3_256(&[ML_DSA_65_KEY_HASH_DOMAIN, bytes].concat()))),
        }
    }
}

#[allow(clippy::large_enum_variant)]
pub(super) enum NearKeyPair {
    Ed25519(Ed25519KeyPair),
    MlDsa65(MlDsa65KeyPair),
}

impl NearKeyPair {
    pub(super) fn ed25519(private_key: &[u8]) -> Result<Self, SignerError> {
        Ok(Self::Ed25519(Ed25519KeyPair::from_private_key(private_key)?))
    }

    pub(super) fn ml_dsa_65(private_key: &[u8]) -> Result<Self, SignerError> {
        if private_key.len() != 32 {
            return Err(SignerError::invalid_input("Invalid Ed25519 private key length"));
        }
        let seed = Zeroizing::new(sha3_256(&Zeroizing::new([ML_DSA_65_SEED_DOMAIN, private_key].concat())));
        Ok(Self::MlDsa65(MlDsa65KeyPair::from_seed(&seed)))
    }

    pub(super) fn from_access_key(private_key: &[u8], access_key: &str) -> Result<Self, SignerError> {
        let ed25519 = Self::ed25519(private_key)?;
        if ed25519.public_key().access_key() == access_key {
            return Ok(ed25519);
        }
        let ml_dsa_65 = Self::ml_dsa_65(private_key)?;
        if ml_dsa_65.public_key().access_key() == access_key {
            return Ok(ml_dsa_65);
        }
        Err(SignerError::invalid_input("NEAR access key does not belong to this wallet"))
    }

    pub(super) fn public_key(&self) -> NearPublicKey {
        match self {
            Self::Ed25519(key_pair) => NearPublicKey::Ed25519(key_pair.public_key_bytes),
            Self::MlDsa65(key_pair) => NearPublicKey::MlDsa65(key_pair.public_key_bytes.clone()),
        }
    }

    pub(super) fn sign(&self, digest: &[u8]) -> Result<Vec<u8>, SignerError> {
        Ok(match self {
            Self::Ed25519(key_pair) => [&[ED25519_KEY_TYPE][..], &key_pair.sign(digest)].concat(),
            Self::MlDsa65(key_pair) => [&[ML_DSA_65_KEY_TYPE][..], &key_pair.sign(digest)?].concat(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_encoding::decode_base58;
    use primitives::testkit::signer_mock::TEST_NEAR_PUBLIC_KEY;

    const PRIVATE_KEY: &str = "3hoMW1HvnRLSFCLZnvPzWeoGwtdHzke34B2cTHM8rhcbG3TbuLKtShTv3DvyejnXKXKBiV7YPkLeqUHN1ghnqpFv";
    const ML_DSA_ACCESS_KEY: &str = "ml-dsa-65-hash:hk8nBRgWHZYDvGMutyVjX2YU8bJtAPeyrrbhoKumH8o";

    #[test]
    fn test_from_access_key() {
        let private_key = decode_base58(PRIVATE_KEY).unwrap();

        assert_eq!(NearKeyPair::from_access_key(&private_key[..32], TEST_NEAR_PUBLIC_KEY).unwrap().public_key().access_key(), TEST_NEAR_PUBLIC_KEY);
        assert_eq!(NearKeyPair::from_access_key(&private_key[..32], ML_DSA_ACCESS_KEY).unwrap().public_key().access_key(), ML_DSA_ACCESS_KEY);
        assert!(NearKeyPair::from_access_key(&private_key[..32], "ed25519:8vUkjKNYjhBASno1gW2G68kR9CRN4FBH8LTkCBVKUMaT").is_err());
        assert!(NearKeyPair::ml_dsa_65(&private_key).is_err());
    }
}
