use curve25519_dalek::{constants::ED25519_BASEPOINT_TABLE, scalar::Scalar};
use gem_hash::sha2::sha512;
use primitives::SignerError;
use zeroize::Zeroizing;

use crate::{ED25519_PUBLIC_KEY_LENGTH, ED25519_SIGNATURE_LENGTH};

pub(crate) const CARDANO_EXTENDED_PRIVATE_KEY_LENGTH: usize = 192;
const KEY_LENGTH: usize = 32;
const PAYMENT_EXTENSION_OFFSET: usize = 32;
const STAKE_SECRET_OFFSET: usize = 96;

pub struct CardanoExtendedKeyPair {
    payment_secret: Zeroizing<[u8; KEY_LENGTH]>,
    payment_extension: Zeroizing<[u8; KEY_LENGTH]>,
    stake_secret: Zeroizing<[u8; KEY_LENGTH]>,
}

impl CardanoExtendedKeyPair {
    pub fn from_private_key(private_key: &[u8]) -> Result<Self, SignerError> {
        if private_key.len() != CARDANO_EXTENDED_PRIVATE_KEY_LENGTH {
            return SignerError::invalid_input_err("invalid Cardano private key length");
        }

        Ok(Self {
            payment_secret: read_key(private_key, 0),
            payment_extension: read_key(private_key, PAYMENT_EXTENSION_OFFSET),
            stake_secret: read_key(private_key, STAKE_SECRET_OFFSET),
        })
    }

    pub fn payment_public_key(&self) -> [u8; ED25519_PUBLIC_KEY_LENGTH] {
        public_key_from_extended_secret(&self.payment_secret)
    }

    pub fn stake_public_key(&self) -> [u8; ED25519_PUBLIC_KEY_LENGTH] {
        public_key_from_extended_secret(&self.stake_secret)
    }

    pub fn sign(&self, message: &[u8]) -> [u8; ED25519_SIGNATURE_LENGTH] {
        let signing_scalar = Zeroizing::new(Scalar::from_bytes_mod_order(*self.payment_secret));
        let public_key = self.payment_public_key();
        let r = Zeroizing::new(scalar_from_hash(&[self.payment_extension.as_slice(), message]));
        let r_bytes = (&*r * ED25519_BASEPOINT_TABLE).compress().to_bytes();
        let k = scalar_from_hash(&[r_bytes.as_slice(), public_key.as_slice(), message]);
        let s = k * *signing_scalar + *r;

        let mut signature = [0u8; ED25519_SIGNATURE_LENGTH];
        signature[..KEY_LENGTH].copy_from_slice(&r_bytes);
        signature[KEY_LENGTH..].copy_from_slice(&s.to_bytes());
        signature
    }
}

pub fn public_key_from_extended_secret(secret: &[u8; KEY_LENGTH]) -> [u8; ED25519_PUBLIC_KEY_LENGTH] {
    let scalar = Zeroizing::new(Scalar::from_bytes_mod_order(*secret));
    (&*scalar * ED25519_BASEPOINT_TABLE).compress().to_bytes()
}

fn read_key(bytes: &[u8], offset: usize) -> Zeroizing<[u8; KEY_LENGTH]> {
    let mut key = Zeroizing::new([0u8; KEY_LENGTH]);
    key.copy_from_slice(&bytes[offset..offset + KEY_LENGTH]);
    key
}

fn scalar_from_hash(parts: &[&[u8]]) -> Scalar {
    Scalar::from_bytes_mod_order_wide(&Zeroizing::new(sha512(&Zeroizing::new(parts.concat()))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::hex;

    #[test]
    fn test_cardano_extended_key_pair() {
        let private_key = hex::decode(
            "d809b1b4b4c74734037f76aace501730a3fe2fca30b5102df99ad3f7c0103e48\
             d54cde47e9041b31f3e6873d700d83f7a937bea746dadfa2c5b0a6a92502356c\
             69272d81c376382b8a87c21370a7ae9618df8da708d1a9490939ec54ebe43000\
             1111111111111111111111111111111111111111111111111111111111111111\
             1111111111111111111111111111111111111111111111111111111111111111\
             1111111111111111111111111111111111111111111111111111111111111111",
        )
        .unwrap();

        let key_pair = CardanoExtendedKeyPair::from_private_key(&private_key).unwrap();

        assert_eq!(hex::encode(key_pair.payment_public_key()), "e6f04522f875c1563682ca876ddb04c2e2e3ae718e3ff9f11c03dd9f9dccf698");
        assert_eq!(
            hex::encode(key_pair.sign(b"Hello world")),
            "1096ddcfb2ad21a4c0d861ef3fabe18841e8de88105b0d8e36430d7992c588634ead4100c32b2800b31b65e014d54a8238bdda63118d829bf0bcf1b631e86f0e"
        );
    }

    #[test]
    fn test_cardano_extended_key_pair_rejects_invalid_length() {
        assert!(CardanoExtendedKeyPair::from_private_key(&[0u8; 32]).is_err());
    }
}
