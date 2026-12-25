use primitives::SignerError;

use super::keys::SuiSigningKey;
use crate::types::personal_message_signing_digest;

pub fn sign_personal_message(message: &[u8], signing_key: &[u8], signers: &[String]) -> Result<String, SignerError> {
    let digest = personal_message_signing_digest(message).map_err(|error| SignerError::invalid_input(error.to_string()))?;
    SuiSigningKey::new(signing_key)?.for_signers(signers)?.sign(&digest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer::testkit::{ED25519_ADDRESS, ML_DSA_65_ADDRESS, ml_dsa_65_public_key, ml_dsa_65_signs, private_key, recovery_phrase_signing_key, sdk_ml_dsa_65_signature};

    const MESSAGE: &[u8] = b"Hello, world!";

    #[test]
    fn test_sign_personal_message() {
        let signature = "ALmKZNcvdmYgYloqKMAq7eSw5neV1mSEKfZProHEh8Ddw+6aJvLpuViFqZCHqwKdCqtzN8a+7jIDQSxbvmt04QDTaUUhl8KlZIHl4tPovwPeI0n2emMVGVaCIgjCM0re4g==";
        let signers = [ED25519_ADDRESS.to_string()];

        assert_eq!(sign_personal_message(MESSAGE, &private_key(), &signers).unwrap(), signature);
        assert_eq!(sign_personal_message(MESSAGE, &recovery_phrase_signing_key(), &signers).unwrap(), signature);
        assert!(sign_personal_message(MESSAGE, &[0u8; 16], &signers).is_err());
    }

    #[test]
    fn test_sign_personal_message_ml_dsa_65() {
        let signers = [ML_DSA_65_ADDRESS.to_string()];

        let signature = sign_personal_message(MESSAGE, &recovery_phrase_signing_key(), &signers).unwrap();

        assert_eq!(ml_dsa_65_public_key(&signature), ml_dsa_65_public_key(sdk_ml_dsa_65_signature()));
        assert!(ml_dsa_65_signs(&personal_message_signing_digest(MESSAGE).unwrap(), &signature));
        assert!(!ml_dsa_65_signs(&personal_message_signing_digest(b"Hello").unwrap(), &signature));
        assert_eq!(
            sign_personal_message(MESSAGE, &private_key(), &signers).unwrap_err(),
            SignerError::invalid_input("Sui address needs a signer this wallet does not have")
        );
    }
}
