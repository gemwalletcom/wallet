use ed25519_dalek::{Signature, Signer as DalekSigner, SigningKey, VerifyingKey};
use zeroize::Zeroizing;

use primitives::SignerError;

/// Byte value representing the Ed25519 scheme in on-chain serialization formats.
pub const ED25519_KEY_TYPE: u8 = 0;
pub const ED25519_PUBLIC_KEY_LENGTH: usize = ed25519_dalek::PUBLIC_KEY_LENGTH;
pub const ED25519_SIGNATURE_LENGTH: usize = ed25519_dalek::SIGNATURE_LENGTH;

#[derive(Debug)]
pub struct Ed25519KeyPair {
    signing_key: SigningKey,
    pub public_key_bytes: [u8; ED25519_PUBLIC_KEY_LENGTH],
}

impl Ed25519KeyPair {
    pub fn from_private_key(private_key: &[u8]) -> Result<Self, SignerError> {
        let key_bytes: Zeroizing<[u8; ed25519_dalek::SECRET_KEY_LENGTH]> = Zeroizing::new(private_key.try_into().map_err(|_| SignerError::invalid_input("Invalid Ed25519 private key length"))?);
        let signing_key = SigningKey::from_bytes(&key_bytes);
        Ok(Self {
            public_key_bytes: signing_key.verifying_key().to_bytes(),
            signing_key,
        })
    }

    pub fn sign(&self, digest: &[u8]) -> [u8; ED25519_SIGNATURE_LENGTH] {
        self.signing_key.sign(digest).to_bytes()
    }
}

pub fn verify_ed25519_signature(public_key: &[u8], message: &[u8], signature: &[u8]) -> bool {
    let (Ok(public_key), Ok(signature)) = (VerifyingKey::try_from(public_key), Signature::from_slice(signature)) else {
        return false;
    };
    public_key.verify_strict(message, &signature).is_ok()
}

#[cfg(test)]
mod tests {
    use primitives::hex;

    use super::*;
    use crate::testkit::TEST_PRIVATE_KEY;

    #[test]
    fn test_verify_ed25519_signature() {
        let key_pair = Ed25519KeyPair::from_private_key(&hex::decode(TEST_PRIVATE_KEY).unwrap()).unwrap();
        let signature = key_pair.sign(b"message");
        let small_order_key = [[1].as_slice(), &[0; 31]].concat();
        let small_order_signature = [small_order_key.as_slice(), &[0; 32]].concat();

        assert!(verify_ed25519_signature(&key_pair.public_key_bytes, b"message", &signature));
        for (public_key, message, signature) in [
            (key_pair.public_key_bytes.as_slice(), b"another".as_slice(), signature.as_slice()),
            (&key_pair.public_key_bytes, b"message", &signature[1..]),
            (&key_pair.public_key_bytes[1..], b"message", &signature),
            (&small_order_key, b"message", &small_order_signature),
        ] {
            assert!(!verify_ed25519_signature(public_key, message, signature), "{} {}", hex::encode(public_key), hex::encode(signature));
        }
    }
}
