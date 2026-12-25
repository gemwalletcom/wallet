use gem_hash::sha2::hmac_sha512;
use gem_keystore::MnemonicSeed;
use zeroize::Zeroizing;

use crate::AccountDerivationError;

use super::crypto::{DerivedChild, split_left_key, split_right_chain_code};
use super::path::{HARDENED_OFFSET, parse_derivation_path};

#[derive(Clone, Copy)]
pub(super) enum Slip10Domain {
    Ed25519,
    MlDsa65,
}

impl Slip10Domain {
    fn master_key(self) -> &'static [u8] {
        match self {
            Self::Ed25519 => b"ed25519 seed",
            Self::MlDsa65 => b"ML-DSA-65 seed",
        }
    }
}

pub(super) fn derive_private_key(domain: Slip10Domain, seed: &MnemonicSeed, path: &str) -> Result<Zeroizing<Vec<u8>>, AccountDerivationError> {
    let child = derive_hardened_child(domain, seed, path)?;
    Ok(Zeroizing::new(child.private_key.to_vec()))
}

pub(super) fn derive_hardened_child(domain: Slip10Domain, seed: &[u8], path: &str) -> Result<DerivedChild, AccountDerivationError> {
    let components = parse_derivation_path(path).ok_or_else(|| AccountDerivationError::invalid_input(format!("invalid derivation path: {path}")))?;
    let mut node = split_node(&hmac_sha512(domain.master_key(), seed));

    for component in components {
        if !component.hardened {
            return Err(AccountDerivationError::unsupported("SLIP-10 mnemonic derivation only supports hardened path components"));
        }
        node = derive_child(&node, component.index);
    }

    Ok(node)
}

fn derive_child(parent: &DerivedChild, index: u32) -> DerivedChild {
    let mut data = Zeroizing::new(Vec::with_capacity(37));
    data.push(0);
    data.extend_from_slice(parent.private_key.as_slice());
    data.extend_from_slice(&(index | HARDENED_OFFSET).to_be_bytes());

    split_node(&hmac_sha512(parent.chain_code.as_slice(), data.as_slice()))
}

fn split_node(output: &[u8; 64]) -> DerivedChild {
    DerivedChild {
        private_key: Zeroizing::new(split_left_key(output)),
        chain_code: Zeroizing::new(split_right_chain_code(output)),
    }
}
