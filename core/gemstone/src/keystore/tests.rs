use gem_encoding::{decode_base58, encode_base58};
use gem_near::NearChainSigner;
use primitives::hex;
use primitives::testkit::TEST_24_WORD_PHRASE;
use primitives::testkit::temp_dir::TempDir;
use primitives::{AccountDataType, Asset, AssetId, Chain, ChainSigner, SignerInput, TransactionFee, TransactionInputType, TransactionLoadInput, TransactionLoadMetadata, WalletType};
use zeroize::Zeroizing;

use super::testkit::mock_phrase_words;
use super::*;
use crate::auth::sign_auth_message_hash;
use crate::message::sign_type::SignMessage;
use crate::message::signer::MessageSigner;
use gem_wallet_connect::SignDigestType;

#[test]
fn test_gem_keystore_solana_export_round_trip() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let stored = keystore.create_store(GemImportType::mock_single_phrase(), b"password".to_vec()).unwrap();
    let exported = keystore.export_private_key(stored.keystore_id, Chain::Solana, b"password".to_vec()).unwrap();
    let keypair = decode_base58(&exported).unwrap();

    assert_eq!(keypair.len(), 64);
    assert_eq!(encode_base58(&keypair[32..]), stored.accounts[0].address);

    let imported = keystore
        .create_store(
            GemImportType::PrivateKey {
                value: exported.clone(),
                chain: Chain::Solana,
            },
            b"password".to_vec(),
        )
        .unwrap();
    assert_eq!(imported.accounts[0].address, stored.accounts[0].address);
    assert_eq!(keystore.export_private_key(imported.keystore_id, Chain::Solana, b"password".to_vec()).unwrap(), exported);
}

#[test]
fn test_gem_keystore_private_key_create_export_delete() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let stored = keystore.create_store(GemImportType::mock_private_key(), b"password".to_vec()).unwrap();

    assert_eq!(stored.wallet_type, WalletType::PrivateKey);
    assert_eq!(stored.accounts[0].address, "0x4ce31c0b2114abe61Ac123E1E6254E961C18D10B");
    assert_eq!(
        keystore.export_private_key(stored.keystore_id.clone(), Chain::Ethereum, b"password".to_vec()).unwrap(),
        "0x30df0ffc2b43717f4653c2a1e827e9dfb3d9364e019cc60092496cd4997d5d6e"
    );
    assert_eq!(
        keystore.add_accounts(stored.keystore_id.clone(), b"password".to_vec(), vec![Chain::Polygon]).unwrap_err().to_string(),
        "add_accounts does not support private-key wallets"
    );
    assert!(keystore.delete(stored.keystore_id).unwrap());
}

#[test]
fn test_gem_keystore_sign_with_keystore_matches_raw_key() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let stored = keystore.create_store(GemImportType::mock_private_key(), b"password".to_vec()).unwrap();
    let raw_key = keystore.private_key(stored.keystore_id.clone(), Chain::Ethereum, b"password".to_vec()).unwrap();

    let signer = MessageSigner::new(SignMessage {
        chain: Chain::Ethereum,
        sign_type: SignDigestType::Eip191,
        data: b"hello world".to_vec(),
    });
    let expected = signer.sign(Zeroizing::new(raw_key)).unwrap();
    let actual = signer.sign_with_keystore(keystore, stored.keystore_id, b"password".to_vec()).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn test_gem_keystore_sign_auth_matches_raw_key() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let stored = keystore.create_store(GemImportType::mock_private_key(), b"password".to_vec()).unwrap();
    let raw_key = keystore.private_key(stored.keystore_id.clone(), Chain::Ethereum, b"password".to_vec()).unwrap();

    // Auth signing through the keystore must match signing the hash with the exported raw key.
    let hash = [7u8; 32];
    let expected = sign_auth_message_hash(hash, Zeroizing::new(raw_key)).unwrap();
    let actual = keystore.sign_auth(stored.keystore_id, Chain::Ethereum, hash, b"password".to_vec()).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn test_gem_keystore_mnemonic_import_create_export_add_accounts() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();

    let import = keystore.preview_import(GemImportType::mock_multicoin_phrase(vec![Chain::Ethereum, Chain::Solana, Chain::Bitcoin])).unwrap();
    assert_eq!(import.wallet_id, "multicoin_0x9858EfFD232B4033E47d90003D41EC34EcaEda94");
    assert_eq!(import.wallet_type, WalletType::Multicoin);
    assert_eq!(import.accounts[0].address, "0x9858EfFD232B4033E47d90003D41EC34EcaEda94");
    assert_eq!(import.accounts[1].address, "HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk");
    assert_eq!(import.accounts[1].derivation_path, "m/44'/501'/0'/0'");
    assert!(import.accounts[2].public_key.as_deref().is_some_and(|public_key| public_key.starts_with("zpub")));

    let stored = keystore.create_store(GemImportType::mock_multicoin_phrase(vec![Chain::Ethereum]), b"password".to_vec()).unwrap();
    assert_eq!(stored.wallet_id, "multicoin_0x9858EfFD232B4033E47d90003D41EC34EcaEda94");
    assert_eq!(stored.wallet_type, WalletType::Multicoin);
    assert_eq!(stored.accounts.len(), 1);
    assert_eq!(keystore.export_recovery_phrase(stored.keystore_id.clone(), b"password".to_vec()).unwrap(), mock_phrase_words());
    assert_eq!(
        keystore.export_private_key(stored.keystore_id.clone(), Chain::Ethereum, b"password".to_vec()).unwrap(),
        "0x1ab42cc412b618bdea3a599e3c9bae199ebf030895b039e9db1e30dafb12b727"
    );
    assert_eq!(
        primitives::hex::encode(keystore.private_key(stored.keystore_id.clone(), Chain::Ethereum, b"password".to_vec()).unwrap()),
        "1ab42cc412b618bdea3a599e3c9bae199ebf030895b039e9db1e30dafb12b727"
    );

    let added = keystore.add_accounts(stored.keystore_id, b"password".to_vec(), vec![Chain::Polygon, Chain::Tron]).unwrap();
    assert_eq!(added[0].chain, Chain::Polygon);
    assert_eq!(added[0].address, "0x9858EfFD232B4033E47d90003D41EC34EcaEda94");
    assert_eq!(added[1].chain, Chain::Tron);
    assert_eq!(added[1].address, "TUEZSdKsoDHQMeZwihtdoBiN46zxhGWYdH");
}

#[test]
fn test_gem_keystore_v4_password_is_opaque_bytes() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let password = vec![0xde, 0xad, 0xbe, 0xef, 0x00, 0xff];
    let stored = keystore.create_store(GemImportType::mock_multicoin_phrase(vec![Chain::Ethereum]), password.clone()).unwrap();

    assert_eq!(keystore.export_recovery_phrase(stored.keystore_id.clone(), password).unwrap(), mock_phrase_words());
    assert!(keystore.export_recovery_phrase(stored.keystore_id, b"deadbeef00ff".to_vec()).is_err());
}

#[test]
fn test_gem_keystore_has_stored_wallets() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    assert!(!keystore.has_stored_wallets().unwrap());

    let stored = keystore.create_store(GemImportType::mock_multicoin_phrase(vec![Chain::Ethereum]), b"password".to_vec()).unwrap();
    assert!(keystore.has_stored_wallets().unwrap());

    keystore.delete(stored.keystore_id).unwrap();
    assert!(!keystore.has_stored_wallets().unwrap());
}

#[test]
fn test_gem_keystore_single_phrase_import_create() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();

    let import = keystore.preview_import(GemImportType::mock_single_phrase()).unwrap();
    assert_eq!(import.wallet_id, "single_solana_HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk");
    assert_eq!(import.wallet_type, WalletType::Single);
    assert_eq!(import.accounts.len(), 1);
    assert_eq!(import.accounts[0].chain, Chain::Solana);
    assert_eq!(import.accounts[0].derivation_path, "m/44'/501'/0'/0'");

    let stored = keystore.create_store(GemImportType::mock_single_phrase(), b"password".to_vec()).unwrap();
    assert_eq!(stored.wallet_id, "single_solana_HAgk14JpMQLgt6rVgv7cBQFJWFto5Dqxi472uT3DKpqk");
    assert_eq!(stored.wallet_type, WalletType::Single);
    assert_eq!(stored.accounts.len(), 1);
    assert_eq!(stored.accounts[0].chain, Chain::Solana);
    assert_eq!(stored.accounts[0].derivation_path, "m/44'/501'/0'/0'");
}

#[test]
fn test_gem_keystore_survives_concurrent_create_read_and_delete() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().to_string_lossy().to_string();
    let password = || b"password".to_vec();
    let threads = 8;

    let created: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let path = path.clone();
                scope.spawn(move || GemKeystore::new(path).unwrap().create_store(GemImportType::mock_single_phrase(), password()).unwrap())
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });

    let keystore_id = created[0].keystore_id.clone();
    assert!(created.iter().all(|stored| stored.keystore_id == keystore_id), "concurrent creates of one wallet must agree on its id");
    let files: Vec<_> = std::fs::read_dir(dir.path())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|extension| extension == "json"))
        .collect();
    assert_eq!(files.len(), 1, "the race must leave one keystore file, not a duplicate per thread");

    let phrases: Vec<_> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|_| {
                let (path, keystore_id) = (path.clone(), keystore_id.clone());
                scope.spawn(move || GemKeystore::new(path).unwrap().export_recovery_phrase(keystore_id, password()).unwrap().join(" "))
            })
            .collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    assert!(phrases.iter().all(|phrase| *phrase == mock_phrase_words().join(" ")), "every concurrent read must return the stored phrase");

    std::thread::scope(|scope| {
        for _ in 0..threads {
            let (path, keystore_id) = (path.clone(), keystore_id.clone());
            scope.spawn(move || GemKeystore::new(path).unwrap().delete(keystore_id));
        }
    });
    assert!(!dir.path().join(format!("{keystore_id}.json")).exists(), "the file must be gone after a concurrent delete");
}

#[test]
fn test_gem_keystore_near_export_round_trip() {
    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let stored = keystore.create_store(GemImportType::mock_multicoin_phrase(vec![Chain::Near]), b"password".to_vec()).unwrap();
    let exported = keystore.export_private_key(stored.keystore_id, Chain::Near, b"password".to_vec()).unwrap();
    let keypair = decode_base58(exported.strip_prefix("ed25519:").unwrap()).unwrap();
    assert_eq!(keypair.len(), 64);
    assert_eq!(hex::encode(&keypair[32..]), stored.accounts[0].address);
    let imported = keystore.preview_import(GemImportType::PrivateKey { value: exported, chain: Chain::Near }).unwrap();
    assert_eq!(imported.accounts[0].address, stored.accounts[0].address);
}

#[test]
fn test_gem_keystore_signs_a_near_account_upgrade_with_the_recovery_phrase_key() {
    const NEP_649_ML_DSA_65_SEED: &str = "e82fe9d0fd2a6af0798736fc2ed44907faf66d4a7a543499e7f1c04f18a7d3c4";

    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let phrase = GemImportType::MulticoinPhrase {
        words: TEST_24_WORD_PHRASE.split_whitespace().map(ToString::to_string).collect(),
        chains: vec![Chain::Near],
    };
    let stored = keystore.create_store(phrase, b"password".to_vec()).unwrap();
    let address = stored.accounts[0].address.clone();
    let private_key = keystore.private_key(stored.keystore_id.clone(), Chain::Near, b"password".to_vec()).unwrap();
    let input = SignerInput::new(
        TransactionLoadInput {
            input_type: TransactionInputType::Account {
                asset: Asset::from_chain(Chain::Near),
                account_type: AccountDataType::Upgrade,
            },
            metadata: TransactionLoadMetadata::Near {
                sequence: 1,
                block_hash: "244ZQ9cgj3CQ6bWBdytfrJMuMQ1jdXLFGnr4HhvtCTnM".to_string(),
                public_key: format!("ed25519:{}", encode_base58(&hex::decode(&address).unwrap())),
            },
            ..TransactionLoadInput::mock_near(&address, &address, "0", 1, "244ZQ9cgj3CQ6bWBdytfrJMuMQ1jdXLFGnr4HhvtCTnM")
        },
        TransactionFee::new_from_fee(0.into(), AssetId::from_chain(Chain::Near)),
    );

    let signed = keystore.sign(stored.keystore_id.clone(), Chain::Near, input.clone(), b"password".to_vec()).unwrap();

    let recovery_phrase_keys = [private_key, hex::decode(NEP_649_ML_DSA_65_SEED).unwrap()].concat();
    assert_eq!(signed.len(), 1);
    assert_eq!(signed[0].data, NearChainSigner.sign_account_action(&input, &recovery_phrase_keys).unwrap());

    let exported = keystore.export_private_key(stored.keystore_id, Chain::Near, b"password".to_vec()).unwrap();
    let imported = keystore.create_store(GemImportType::PrivateKey { value: exported, chain: Chain::Near }, b"password".to_vec()).unwrap();

    assert_eq!(imported.accounts[0].address, address);
    assert!(
        keystore
            .sign(imported.keystore_id, Chain::Near, input, b"password".to_vec())
            .unwrap_err()
            .to_string()
            .contains("NEAR account upgrade needs the wallet's recovery phrase")
    );
}

#[test]
fn test_gem_keystore_signs_a_sui_transfer_with_the_key_the_address_accepts() {
    const ED25519_ADDRESS: &str = "0xf4249184879f728bbef51b9830e98994097fc3fbfbe371e043d22a2de80bdac9";
    const ML_DSA_65_ADDRESS: &str = "0x752d37fe9398982b16785b078b30e321057addef43ce025f9c0d6b6de8196be7";
    let message_bytes = include_str!("../../../crates/gem_sui/testdata/transfer_message_bytes.txt").trim();
    let ml_dsa_65_signature = include_str!("../../../crates/gem_sui/testdata/transfer_signature_ml_dsa_65.txt").trim();
    let (transaction, _) = message_bytes.split_once('_').unwrap();

    let dir = TempDir::new().unwrap();
    let keystore = GemKeystore::new(dir.path().to_string_lossy().to_string()).unwrap();
    let phrase = GemImportType::MulticoinPhrase {
        words: TEST_24_WORD_PHRASE.split_whitespace().map(ToString::to_string).collect(),
        chains: vec![Chain::Sui],
    };
    let stored = keystore.create_store(phrase, b"password".to_vec()).unwrap();
    let input = |signers: &[&str]| {
        SignerInput::new(
            TransactionLoadInput {
                metadata: TransactionLoadMetadata::Sui {
                    message_bytes: message_bytes.to_string(),
                    signers: signers.iter().map(ToString::to_string).collect(),
                },
                ..TransactionLoadInput::mock()
            },
            TransactionFee::new_from_fee(0.into(), AssetId::from_chain(Chain::Sui)),
        )
    };
    let sign = |keystore_id: &str, signers: &[&str]| keystore.sign(keystore_id.to_string(), Chain::Sui, input(signers), b"password".to_vec());

    assert_eq!(stored.accounts[0].address, ED25519_ADDRESS);

    let upgraded = sign(&stored.keystore_id, &[ML_DSA_65_ADDRESS]).unwrap();
    assert_eq!(upgraded.len(), 1);
    assert_eq!(upgraded[0].data, format!("{transaction}_{ml_dsa_65_signature}"));

    let ed25519 = sign(&stored.keystore_id, &[ED25519_ADDRESS]).unwrap();
    assert_eq!(gem_encoding::decode_base64(ed25519[0].data.split_once('_').unwrap().1).unwrap().len(), 97);

    let exported = keystore.export_private_key(stored.keystore_id, Chain::Sui, b"password".to_vec()).unwrap();
    let imported = keystore.create_store(GemImportType::PrivateKey { value: exported, chain: Chain::Sui }, b"password".to_vec()).unwrap();

    assert_eq!(imported.accounts[0].address, ED25519_ADDRESS);
    assert_eq!(sign(&imported.keystore_id, &[ED25519_ADDRESS]).unwrap()[0].data, ed25519[0].data);
    assert!(sign(&imported.keystore_id, &[ML_DSA_65_ADDRESS]).unwrap_err().to_string().contains("Sui address needs a signer this wallet does not have"));
}
