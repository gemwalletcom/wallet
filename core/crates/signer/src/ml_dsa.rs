use ml_dsa::{MlDsa65, Seed, SigningKey};
use zeroize::Zeroizing;

use primitives::SignerError;

pub struct MlDsa65KeyPair {
    signing_key: Box<SigningKey<MlDsa65>>,
    pub public_key_bytes: Vec<u8>,
}

impl MlDsa65KeyPair {
    pub fn from_seed(seed: &[u8; 32]) -> Self {
        let seed = Zeroizing::new(Seed::from(*seed));
        let signing_key = Box::new(SigningKey::<MlDsa65>::from_seed(&seed));
        Self {
            public_key_bytes: signing_key.expanded_key().verifying_key().encode().to_vec(),
            signing_key,
        }
    }

    pub fn sign(&self, message: &[u8]) -> Result<Vec<u8>, SignerError> {
        let signature = self.signing_key.expanded_key().sign_deterministic(message, &[]).map_err(SignerError::from_display)?;
        Ok(signature.encode().to_vec())
    }
}

#[cfg(test)]
mod tests {
    use ml_dsa::{EncodedSignature, EncodedVerifyingKey, Signature, VerifyingKey};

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

        let verifying_key = VerifyingKey::<MlDsa65>::decode(&EncodedVerifyingKey::<MlDsa65>::try_from(key_pair.public_key_bytes.as_slice()).unwrap());
        let signature = Signature::<MlDsa65>::decode(&EncodedSignature::<MlDsa65>::try_from(signature.as_slice()).unwrap()).unwrap();
        assert!(verifying_key.verify_with_context(message, &[], &signature));
        assert!(!verifying_key.verify_with_context(b"other message", &[], &signature));
    }
}
