use gem_encoding::{decode_base64, encode_base64};

use crate::SuiError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignatureScheme {
    Ed25519,
    MlDsa65,
}

impl SignatureScheme {
    pub const fn flag(self) -> u8 {
        match self {
            Self::Ed25519 => 0,
            Self::MlDsa65 => 7,
        }
    }

    const fn signature_length(self) -> usize {
        match self {
            Self::Ed25519 => 64,
            Self::MlDsa65 => 3309,
        }
    }

    const fn public_key_length(self) -> usize {
        match self {
            Self::Ed25519 => 32,
            Self::MlDsa65 => 1952,
        }
    }

    const fn user_signature_length(self) -> usize {
        1 + self.signature_length() + self.public_key_length()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserSignature {
    scheme: SignatureScheme,
    bytes: Vec<u8>,
}

impl UserSignature {
    pub const ED25519_LENGTH: usize = SignatureScheme::Ed25519.user_signature_length();

    pub fn new(scheme: SignatureScheme, signature: &[u8], public_key: &[u8]) -> Result<Self, SuiError> {
        if signature.len() != scheme.signature_length() {
            return Err(SuiError::invalid_input(format!("Expected {} byte {scheme:?} signature, got {}", scheme.signature_length(), signature.len())));
        }
        if public_key.len() != scheme.public_key_length() {
            return Err(SuiError::invalid_input(format!("Expected {} byte {scheme:?} public key, got {}", scheme.public_key_length(), public_key.len())));
        }
        Ok(Self {
            scheme,
            bytes: [&[scheme.flag()], signature, public_key].concat(),
        })
    }

    pub fn from_base64(value: &str) -> Result<Self, SuiError> {
        let bytes = decode_base64(value).map_err(SuiError::from_display)?;
        [SignatureScheme::Ed25519, SignatureScheme::MlDsa65]
            .into_iter()
            .find(|scheme| bytes.first() == Some(&scheme.flag()) && bytes.len() == scheme.user_signature_length())
            .map(|scheme| Self { scheme, bytes })
            .ok_or_else(|| SuiError::invalid_input("Unsupported Sui signature"))
    }

    pub fn scheme(&self) -> u8 {
        self.scheme.flag()
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn to_base64(&self) -> String {
        encode_base64(&self.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_user_signature() {
        for (scheme, flag, signature_length, public_key_length) in [(SignatureScheme::Ed25519, 0, 64, 32), (SignatureScheme::MlDsa65, 7, 3309, 1952)] {
            let signature = UserSignature::new(scheme, &vec![1; signature_length], &vec![2; public_key_length]).unwrap();

            assert_eq!(signature.as_bytes(), [vec![flag], vec![1; signature_length], vec![2; public_key_length]].concat());
            assert_eq!(signature.scheme(), flag);
            assert_eq!(UserSignature::from_base64(&signature.to_base64()).unwrap(), signature);
            assert!(UserSignature::new(scheme, &vec![1; signature_length - 1], &vec![2; public_key_length]).is_err());
            assert!(UserSignature::new(scheme, &vec![1; signature_length], &vec![2; public_key_length + 1]).is_err());
        }

        assert_eq!(UserSignature::ED25519_LENGTH, 97);
        assert!(UserSignature::from_base64(&encode_base64(&[vec![1], vec![0; 96]].concat())).is_err());
        assert!(UserSignature::from_base64(&encode_base64(&[vec![7], vec![0; 96]].concat())).is_err());
        assert!(UserSignature::from_base64(&encode_base64(&[vec![0], vec![0; 5261]].concat())).is_err());
        assert!(UserSignature::from_base64("").is_err());
    }
}
