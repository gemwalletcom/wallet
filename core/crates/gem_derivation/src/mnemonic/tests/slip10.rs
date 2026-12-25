use primitives::hex;

use crate::AccountDerivationError;

use super::super::slip10::{Slip10Domain, derive_hardened_child};

#[test]
fn test_derive_hardened_child_published_vectors() {
    for (domain, seed, path, private_key, chain_code) in [
        (
            Slip10Domain::Ed25519,
            "000102030405060708090a0b0c0d0e0f",
            "m/0'/1'/2'/2'/1000000000'",
            "8f94d394a8e8fd6b1bc2f3f49f5c47e385281d5c17e65324b0f62483e37e8793",
            "68789923a0cac2cd5a29172a475fe9e0fb14cd6adb5ad98a3fa70333e7afa230",
        ),
        (
            Slip10Domain::Ed25519,
            "fffcf9f6f3f0edeae7e4e1dedbd8d5d2cfccc9c6c3c0bdbab7b4b1aeaba8a5a29f9c999693908d8a8784817e7b7875726f6c696663605d5a5754514e4b484542",
            "m/0'/2147483647'/1'/2147483646'/2'",
            "551d333177df541ad876a60ea71f00447931c0a9da16f227c11ea080d7391b8d",
            "5d70af781f3a37b829f0d060924d5e960bdc02e85423494afc0b1a41bbe196d4",
        ),
        (
            Slip10Domain::MlDsa65,
            "000102030405060708090a0b0c0d0e0f",
            "m/0'/1'/2'/2'/1000000000'",
            "3a7a1bdc57af0ee8a92da8ec4d900ecfeb269c13073127f032794af13f86c038",
            "dc65d6cf4fa993c2f04fae2b41d70d8c5ba4c9d2042ea5720bf42a2315a6b7db",
        ),
        (
            Slip10Domain::MlDsa65,
            "fffcf9f6f3f0edeae7e4e1dedbd8d5d2cfccc9c6c3c0bdbab7b4b1aeaba8a5a29f9c999693908d8a8784817e7b7875726f6c696663605d5a5754514e4b484542",
            "m/0'/2147483647'/1'/2147483646'/2'",
            "b73d5dd516a99ab278011406a328066f80f34c1ae878aa9fa5b92c4ef95a965f",
            "55a202d3f7803dd79e31c454e65eb7da49dee824b467bfed5204df980e71571d",
        ),
    ] {
        let child = derive_hardened_child(domain, &hex::decode(seed).unwrap(), path).unwrap();
        assert_eq!(hex::encode(child.private_key.as_slice()), private_key);
        assert_eq!(hex::encode(child.chain_code.as_slice()), chain_code);
    }
}

#[test]
fn test_derive_hardened_child_rejects_invalid_paths() {
    for path in ["m/0", "m/44/397'/0'", "m/44'/397/0'", "m/44'/397'/0"] {
        assert_eq!(
            derive_hardened_child(Slip10Domain::Ed25519, &[], path).err(),
            Some(AccountDerivationError::unsupported("SLIP-10 mnemonic derivation only supports hardened path components"))
        );
    }
    for path in ["", "44'/397'", "m/", "m/44'//0'", "m/2147483648'"] {
        assert_eq!(
            derive_hardened_child(Slip10Domain::Ed25519, &[], path).err(),
            Some(AccountDerivationError::invalid_input(format!("invalid derivation path: {path}")))
        );
    }
}
