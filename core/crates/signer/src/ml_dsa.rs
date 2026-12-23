use gem_crypto::random;
use mysten_mldsa_native_rs::{RND_LENGTH, SEED_LENGTH, SigningKey, SigningKeySeed};
use zeroize::Zeroizing;

use primitives::SignerError;

pub struct MlDsa65KeyPair {
    signing_key: SigningKey,
    pub public_key_bytes: Vec<u8>,
}

impl MlDsa65KeyPair {
    pub fn from_seed(seed: &[u8; SEED_LENGTH]) -> Self {
        let (signing_key, verifying_key) = SigningKeySeed::from(*seed).expand();
        Self {
            signing_key,
            public_key_bytes: verifying_key.as_bytes().to_vec(),
        }
    }

    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, SignerError> {
        let mut randomness = Zeroizing::new([0u8; RND_LENGTH]);
        random::fill(randomness.as_mut_slice()).map_err(SignerError::from_display)?;
        self.sign_with_randomness(message, &randomness)
    }

    fn sign_with_randomness(&self, message: &[u8], randomness: &[u8; RND_LENGTH]) -> Result<Vec<u8>, SignerError> {
        let signature = self.signing_key.sign(message, &[], randomness).map_err(SignerError::from_display)?;
        Ok(signature.as_bytes().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use mysten_mldsa_native_rs::{Signature, VerifyingKey};

    use super::*;
    use primitives::hex;

    #[test]
    fn test_ml_dsa_65_matches_the_wycheproof_vector() {
        let public_key = hex::decode(include_str!("../testdata/ml_dsa_65_wycheproof_public_key.hex").trim()).unwrap();
        let signature = hex::decode(include_str!("../testdata/ml_dsa_65_wycheproof_signature.hex").trim()).unwrap();
        let key_pair = MlDsa65KeyPair::from_seed(&[0x2a; SEED_LENGTH]);

        assert_eq!(key_pair.public_key_bytes, public_key);
        assert_eq!(key_pair.sign_with_randomness(b"Hello world", &[0u8; RND_LENGTH]).unwrap(), signature);
    }

    #[test]
    fn test_ml_dsa_65_signs_with_fresh_randomness_and_verifies_only_for_its_message() {
        let key_pair = MlDsa65KeyPair::from_seed(&[7u8; SEED_LENGTH]);
        let verifying_key = VerifyingKey::from_bytes(&key_pair.public_key_bytes).unwrap();
        let signature = key_pair.sign(b"test message").unwrap();

        assert_ne!(key_pair.sign(b"test message").unwrap(), signature);

        let signature = Signature::from_bytes(&signature).unwrap();
        assert!(verifying_key.verify(b"test message", &[], &signature).is_ok());
        assert!(verifying_key.verify(b"other message", &[], &signature).is_err());
    }
}
