use gem_encoding::encode_base58;
use gem_hash::sha3::sha3_256;
use primitives::SignerError;
use signer::{ED25519_KEY_TYPE, Ed25519KeyPair, MlDsa65KeyPair};

use crate::constants::{ED25519_KEY_PREFIX, ML_DSA_65_KEY_HASH_PREFIX};

const ML_DSA_65_KEY_TYPE: u8 = 2;
const ED25519_PRIVATE_KEY_LEN: usize = 32;
const ML_DSA_65_SEED_LEN: usize = 32;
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

pub(super) struct NearSigningKey<'a> {
    ed25519_private_key: &'a [u8],
    ml_dsa_65_seed: Option<&'a [u8; ML_DSA_65_SEED_LEN]>,
}

impl<'a> NearSigningKey<'a> {
    pub(super) fn new(signing_key: &'a [u8]) -> Result<Self, SignerError> {
        let invalid_length = || SignerError::invalid_input("Invalid NEAR signing key length");
        let (ed25519_private_key, ml_dsa_65_seed) = signing_key.split_at_checked(ED25519_PRIVATE_KEY_LEN).ok_or_else(invalid_length)?;
        let ml_dsa_65_seed: Option<&[u8; ML_DSA_65_SEED_LEN]> = match ml_dsa_65_seed.len() {
            0 => None,
            _ => Some(ml_dsa_65_seed.try_into().map_err(|_| invalid_length())?),
        };
        if let Some(ml_dsa_65_seed) = ml_dsa_65_seed
            && *ml_dsa_65_seed == Ed25519KeyPair::from_private_key(ed25519_private_key)?.public_key_bytes
        {
            return Err(SignerError::invalid_input("NEAR signing key is an Ed25519 key pair"));
        }
        Ok(Self { ed25519_private_key, ml_dsa_65_seed })
    }

    pub(super) fn ed25519(&self) -> Result<NearKeyPair, SignerError> {
        Ok(NearKeyPair::Ed25519(Ed25519KeyPair::from_private_key(self.ed25519_private_key)?))
    }

    pub(super) fn ml_dsa_65(&self) -> Option<NearKeyPair> {
        self.ml_dsa_65_seed.map(|seed| NearKeyPair::MlDsa65(MlDsa65KeyPair::from_seed(seed)))
    }

    pub(super) fn for_access_key(&self, access_key: &str) -> Result<NearKeyPair, SignerError> {
        let ed25519 = self.ed25519()?;
        if ed25519.public_key().access_key() == access_key {
            return Ok(ed25519);
        }
        match self.ml_dsa_65() {
            Some(ml_dsa_65) if ml_dsa_65.public_key().access_key() == access_key => Ok(ml_dsa_65),
            Some(_) | None => Err(SignerError::invalid_input("NEAR access key does not belong to this wallet")),
        }
    }
}

impl NearKeyPair {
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
    use crate::signer::testkit::{ML_DSA_ACCESS_KEY, ed25519_key_pair, private_key, recovery_phrase_signing_key};
    use primitives::testkit::signer_mock::TEST_NEAR_PUBLIC_KEY;

    #[test]
    fn test_for_access_key() {
        let signing_key = recovery_phrase_signing_key();
        let recovery_phrase = NearSigningKey::new(&signing_key).unwrap();

        assert_eq!(recovery_phrase.for_access_key(TEST_NEAR_PUBLIC_KEY).unwrap().public_key().access_key(), TEST_NEAR_PUBLIC_KEY);
        assert_eq!(recovery_phrase.for_access_key(ML_DSA_ACCESS_KEY).unwrap().public_key().access_key(), ML_DSA_ACCESS_KEY);
        assert!(recovery_phrase.for_access_key("ed25519:8vUkjKNYjhBASno1gW2G68kR9CRN4FBH8LTkCBVKUMaT").is_err());

        let private_key = private_key();
        let imported_key = NearSigningKey::new(&private_key).unwrap();

        assert_eq!(imported_key.for_access_key(TEST_NEAR_PUBLIC_KEY).unwrap().public_key().access_key(), TEST_NEAR_PUBLIC_KEY);
        assert!(imported_key.ml_dsa_65().is_none());
        assert!(imported_key.for_access_key(ML_DSA_ACCESS_KEY).is_err());

        assert!(NearSigningKey::new(&signing_key[..33]).is_err());
        assert!(NearSigningKey::new(&[]).is_err());
        assert!(NearSigningKey::new(&ed25519_key_pair()).is_err());
    }
}
