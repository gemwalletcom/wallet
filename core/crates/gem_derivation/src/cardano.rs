use signer::{CardanoExtendedKeyPair, ED25519_PUBLIC_KEY_LENGTH};

use crate::{AccountDerivationError, read_array};

pub(crate) fn address_from_public_keys(public_keys: &[u8]) -> Result<String, AccountDerivationError> {
    if public_keys.len() != ED25519_PUBLIC_KEY_LENGTH * 2 {
        return Err(AccountDerivationError::invalid_input("invalid Cardano public keys length"));
    }

    Ok(gem_cardano::address_from_public_keys(read_array(public_keys, 0), read_array(public_keys, ED25519_PUBLIC_KEY_LENGTH))?)
}

pub(crate) fn public_keys_from_extended_private_key(private_key: &[u8]) -> Result<Vec<u8>, AccountDerivationError> {
    let key_pair = CardanoExtendedKeyPair::from_private_key(private_key)?;
    Ok([key_pair.payment_public_key(), key_pair.stake_public_key()].concat())
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{decode_hex, hex};

    #[test]
    fn test_cardano_address_from_public_keys() {
        let private_key = decode_hex(
            "e8c8c5b2df13f3abed4e6b1609c808e08ff959d7e6fc3d849e3f2880550b5744\
             37aa559095324d78459b9bb2da069da32337e1cc5da78f48e1bd084670107f31\
             10f3245ddf9132ecef98c670272ef39c03a232107733d4a1d28cb53318df26fa\
             e0d152bb611cb9ff34e945e4ff627e6fba81da687a601a879759cd76530b5744\
             424db69a75edd4780a5fbc05d1a3c84ac4166ff8e424808481dd8e77627ce5f5\
             bf2eea84515a4e16c4ff06c92381822d910b5cbf9e9c144e1fb76a6291af7276",
        )
        .unwrap();

        let public_keys = public_keys_from_extended_private_key(&private_key).unwrap();

        assert_eq!(hex::encode(&public_keys[..ED25519_PUBLIC_KEY_LENGTH]), "fafa7eb4146220db67156a03a5f7a79c666df83eb31abbfbe77c85e06d40da31");
        assert_eq!(
            address_from_public_keys(&public_keys).unwrap(),
            "addr1qxxe304qg9py8hyyqu8evfj4wln7dnms943wsugpdzzsxnkvvjljtzuwxvx0pnwelkcruy95ujkq3aw6rl0vvg32x35qc92xkq"
        );
    }
}
