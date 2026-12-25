use primitives::SignerError;

use crate::{Ed25519KeyPair, MlDsa65KeyPair};

const ED25519_PRIVATE_KEY_LEN: usize = 32;
const ML_DSA_65_SEED_LEN: usize = 32;

pub struct Ed25519MlDsa65SigningKey<'a> {
    ed25519_private_key: &'a [u8],
    ml_dsa_65_seed: Option<&'a [u8; ML_DSA_65_SEED_LEN]>,
}

impl<'a> Ed25519MlDsa65SigningKey<'a> {
    pub fn new(signing_key: &'a [u8]) -> Result<Self, SignerError> {
        let invalid_length = || SignerError::invalid_input("Invalid signing key length");
        let (ed25519_private_key, ml_dsa_65_seed) = signing_key.split_at_checked(ED25519_PRIVATE_KEY_LEN).ok_or_else(invalid_length)?;
        let ml_dsa_65_seed: Option<&[u8; ML_DSA_65_SEED_LEN]> = match ml_dsa_65_seed.len() {
            0 => None,
            _ => Some(ml_dsa_65_seed.try_into().map_err(|_| invalid_length())?),
        };
        if let Some(ml_dsa_65_seed) = ml_dsa_65_seed
            && *ml_dsa_65_seed == Ed25519KeyPair::from_private_key(ed25519_private_key)?.public_key_bytes
        {
            return Err(SignerError::invalid_input("Signing key is an Ed25519 key pair"));
        }
        Ok(Self { ed25519_private_key, ml_dsa_65_seed })
    }

    pub fn ed25519(&self) -> Result<Ed25519KeyPair, SignerError> {
        Ed25519KeyPair::from_private_key(self.ed25519_private_key)
    }

    pub fn ml_dsa_65(&self) -> Option<MlDsa65KeyPair> {
        self.ml_dsa_65_seed.map(MlDsa65KeyPair::from_seed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::TEST_PRIVATE_KEY;
    use primitives::hex;

    #[test]
    fn test_ed25519_ml_dsa_65_signing_key() {
        let private_key = hex::decode(TEST_PRIVATE_KEY).unwrap();
        let public_key = Ed25519KeyPair::from_private_key(&private_key).unwrap().public_key_bytes;
        let recovery_phrase_key = [private_key.as_slice(), &[7u8; 32]].concat();

        let imported = Ed25519MlDsa65SigningKey::new(&private_key).unwrap();
        assert_eq!(imported.ed25519().unwrap().public_key_bytes, public_key);
        assert!(imported.ml_dsa_65().is_none());

        let recovery_phrase = Ed25519MlDsa65SigningKey::new(&recovery_phrase_key).unwrap();
        assert_eq!(recovery_phrase.ed25519().unwrap().public_key_bytes, public_key);
        assert_eq!(recovery_phrase.ml_dsa_65().unwrap().public_key_bytes, MlDsa65KeyPair::from_seed(&[7u8; 32]).public_key_bytes);

        assert!(Ed25519MlDsa65SigningKey::new(&[]).is_err());
        assert!(Ed25519MlDsa65SigningKey::new(&recovery_phrase_key[..33]).is_err());
        assert!(Ed25519MlDsa65SigningKey::new(&[recovery_phrase_key.as_slice(), &[0]].concat()).is_err());
        assert_eq!(
            Ed25519MlDsa65SigningKey::new(&[private_key.as_slice(), &public_key].concat()).err(),
            Some(SignerError::invalid_input("Signing key is an Ed25519 key pair"))
        );
    }
}
