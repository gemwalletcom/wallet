use std::str::FromStr;

use primitives::SignerError;
use signer::{Ed25519KeyPair, Ed25519MlDsa65SigningKey, MlDsa65KeyPair};

use crate::{
    address::SuiAddress,
    types::{Address, SignatureScheme, UserSignature},
};

#[allow(clippy::large_enum_variant)]
pub(super) enum SuiKeyPair {
    Ed25519(Ed25519KeyPair),
    MlDsa65(MlDsa65KeyPair),
}

impl SuiKeyPair {
    fn address(&self) -> Address {
        match self {
            Self::Ed25519(key_pair) => SuiAddress::from_public_key(SignatureScheme::Ed25519, &key_pair.public_key_bytes).into(),
            Self::MlDsa65(key_pair) => SuiAddress::from_public_key(SignatureScheme::MlDsa65, &key_pair.public_key_bytes).into(),
        }
    }

    pub(super) fn sign(&self, digest: &[u8]) -> Result<String, SignerError> {
        let signature = match self {
            Self::Ed25519(key_pair) => UserSignature::new(SignatureScheme::Ed25519, &key_pair.sign(digest), &key_pair.public_key_bytes),
            Self::MlDsa65(key_pair) => UserSignature::new(SignatureScheme::MlDsa65, &key_pair.sign(digest)?, &key_pair.public_key_bytes),
        };
        signature.map(|signature| signature.to_base64()).map_err(|error| SignerError::invalid_input(error.to_string()))
    }
}

pub(super) struct SuiSigningKey<'a>(Ed25519MlDsa65SigningKey<'a>);

impl<'a> SuiSigningKey<'a> {
    pub(super) fn new(signing_key: &'a [u8]) -> Result<Self, SignerError> {
        Ed25519MlDsa65SigningKey::new(signing_key).map(Self)
    }

    pub(super) fn ed25519(&self) -> Result<SuiKeyPair, SignerError> {
        self.0.ed25519().map(SuiKeyPair::Ed25519)
    }

    pub(super) fn for_signers(&self, signers: &[String]) -> Result<SuiKeyPair, SignerError> {
        let signers = signers
            .iter()
            .map(|signer| Address::from_str(signer))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| SignerError::invalid_input(error.to_string()))?;
        let ed25519 = self.ed25519()?;
        if signers.contains(&ed25519.address()) {
            return Ok(ed25519);
        }
        match self.0.ml_dsa_65().map(SuiKeyPair::MlDsa65) {
            Some(ml_dsa_65) if signers.contains(&ml_dsa_65.address()) => Ok(ml_dsa_65),
            Some(_) | None => Err(SignerError::invalid_input("Sui address needs a signer this wallet does not have")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::signer::testkit::{ED25519_ADDRESS, ML_DSA_65_ADDRESS, OTHER_ADDRESS, private_key, recovery_phrase_signing_key};

    fn signer_address(signing_key: &[u8], signers: &[&str]) -> Result<String, SignerError> {
        let signers: Vec<String> = signers.iter().map(ToString::to_string).collect();
        SuiSigningKey::new(signing_key)?.for_signers(&signers).map(|key_pair| key_pair.address().to_string())
    }

    #[test]
    fn test_for_signers() {
        let recovery_phrase = recovery_phrase_signing_key();

        assert_eq!(signer_address(&recovery_phrase, &[ED25519_ADDRESS]).unwrap(), ED25519_ADDRESS);
        assert_eq!(signer_address(&recovery_phrase, &[ML_DSA_65_ADDRESS]).unwrap(), ML_DSA_65_ADDRESS);
        assert_eq!(signer_address(&recovery_phrase, &[OTHER_ADDRESS, ML_DSA_65_ADDRESS]).unwrap(), ML_DSA_65_ADDRESS);
        assert_eq!(signer_address(&recovery_phrase, &[ML_DSA_65_ADDRESS, ED25519_ADDRESS]).unwrap(), ED25519_ADDRESS);

        let missing = SignerError::invalid_input("Sui address needs a signer this wallet does not have");
        assert_eq!(signer_address(&recovery_phrase, &[OTHER_ADDRESS]).unwrap_err(), missing);
        assert_eq!(signer_address(&recovery_phrase, &[]).unwrap_err(), missing);
        assert!(signer_address(&recovery_phrase, &["invalid"]).is_err());

        let imported = private_key();

        assert_eq!(signer_address(&imported, &[ED25519_ADDRESS]).unwrap(), ED25519_ADDRESS);
        assert_eq!(signer_address(&imported, &[ML_DSA_65_ADDRESS]).unwrap_err(), missing);
    }
}
