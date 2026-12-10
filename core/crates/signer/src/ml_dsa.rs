use mysten_mldsa_native_rs::{RND_LENGTH, SigningKey, SigningKeySeed};

use primitives::SignerError;

const DETERMINISTIC_RANDOMNESS: [u8; RND_LENGTH] = [0u8; RND_LENGTH];

pub struct MlDsa65KeyPair {
    signing_key: SigningKey,
    pub public_key_bytes: Vec<u8>,
}

impl MlDsa65KeyPair {
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let (signing_key, verifying_key) = SigningKeySeed::from(*seed).expand();
        Self {
            signing_key,
            public_key_bytes: verifying_key.as_bytes().to_vec(),
        }
    }

    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, SignerError> {
        let signature = self.signing_key.sign(message, &[], &DETERMINISTIC_RANDOMNESS).map_err(SignerError::from_display)?;
        Ok(signature.as_bytes().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use mysten_mldsa_native_rs::{Signature, VerifyingKey};

    use super::*;
    use primitives::hex;

    #[test]
    fn test_ml_dsa_65_sign() {
        let key_pair = MlDsa65KeyPair::from_seed(&[7u8; 32]);
        let message = b"test message";

        let signature = key_pair.sign(message).unwrap();

        assert_eq!(key_pair.public_key_bytes.len(), 1952);
        assert_eq!(signature.len(), 3309);
        assert_eq!(MlDsa65KeyPair::from_seed(&[7u8; 32]).sign(message).unwrap(), signature);
        assert_eq!(hex::encode(&key_pair.public_key_bytes[..16]), "37584a6e4279aecee130eea890904536");

        let verifying_key = VerifyingKey::from_bytes(&key_pair.public_key_bytes).unwrap();
        let signature = Signature::from_bytes(&signature).unwrap();
        assert!(verifying_key.verify(message, &[], &signature).is_ok());
        assert!(verifying_key.verify(b"other message", &[], &signature).is_err());
    }
}
