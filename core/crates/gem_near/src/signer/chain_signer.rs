use crate::signer::models::NearTransaction;
use crate::signer::signing;
use primitives::{AccountDataType, ChainSigner, SignerError, SignerInput, TransactionInputType};

#[derive(Default)]
pub struct NearChainSigner;

impl ChainSigner for NearChainSigner {
    fn sign_transfer(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        let transaction = NearTransaction::from_transfer_input(input)?;
        signing::sign(&transaction, private_key)
    }

    fn sign_token_transfer(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        let transaction = NearTransaction::from_token_transfer_input(input)?;
        signing::sign(&transaction, private_key)
    }

    fn sign_account_action(&self, input: &SignerInput, private_key: &[u8]) -> Result<String, SignerError> {
        let TransactionInputType::Account { account_type, .. } = &input.input_type else {
            return Err(SignerError::invalid_input("NEAR account action requires an account input"));
        };
        match account_type {
            AccountDataType::Upgrade => signing::sign(&NearTransaction::from_account_upgrade_input(input, private_key)?, private_key),
            AccountDataType::Activate => Err(SignerError::invalid_input("NEAR accounts need no activation")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gem_encoding::decode_base58;
    use primitives::testkit::signer_mock::TEST_NEAR_PUBLIC_KEY;
    use primitives::{Asset, AssetId, Chain, FeeOption, TransactionFee, TransactionLoadInput, TransactionLoadMetadata};

    const PRIVATE_KEY: &str = "3hoMW1HvnRLSFCLZnvPzWeoGwtdHzke34B2cTHM8rhcbG3TbuLKtShTv3DvyejnXKXKBiV7YPkLeqUHN1ghnqpFv";
    const BLOCK_HASH: &str = "244ZQ9cgj3CQ6bWBdytfrJMuMQ1jdXLFGnr4HhvtCTnM";
    const ML_DSA_ACCESS_KEY: &str = "ml-dsa-65-hash:hk8nBRgWHZYDvGMutyVjX2YU8bJtAPeyrrbhoKumH8o";

    fn fee() -> TransactionFee {
        TransactionFee::new_from_fee(0.into(), AssetId::from_chain(Chain::Near))
    }

    fn metadata(sequence: u64, public_key: &str) -> TransactionLoadMetadata {
        TransactionLoadMetadata::Near {
            sequence,
            block_hash: BLOCK_HASH.to_string(),
            public_key: public_key.to_string(),
        }
    }

    fn account_upgrade_input(public_key: &str) -> SignerInput {
        SignerInput::new(
            TransactionLoadInput {
                input_type: TransactionInputType::Account {
                    asset: Asset::from_chain(Chain::Near),
                    account_type: AccountDataType::Upgrade,
                },
                metadata: metadata(1, public_key),
                ..TransactionLoadInput::mock_near("test.near", "test.near", "0", 1, BLOCK_HASH)
            },
            fee(),
        )
    }

    fn transfer_input(public_key: &str) -> SignerInput {
        SignerInput::new(
            TransactionLoadInput {
                metadata: metadata(2, public_key),
                ..TransactionLoadInput::mock_near("test.near", "whatever.near", "1", 2, BLOCK_HASH)
            },
            fee(),
        )
    }

    #[test]
    fn test_sign_near_account_upgrade() {
        let private_key = decode_base58(PRIVATE_KEY).unwrap();

        let signed = NearChainSigner.sign_account_action(&account_upgrade_input(TEST_NEAR_PUBLIC_KEY), &private_key[..32]).unwrap();

        assert_eq!(signed, include_str!("../../testdata/signed_account_upgrade.txt").trim());
        assert!(NearChainSigner.sign_account_action(&account_upgrade_input(ML_DSA_ACCESS_KEY), &private_key[..32]).is_err());
    }

    #[test]
    fn test_sign_near_transfer_ml_dsa() {
        let private_key = decode_base58(PRIVATE_KEY).unwrap();

        let signed = NearChainSigner.sign_transfer(&transfer_input(ML_DSA_ACCESS_KEY), &private_key[..32]).unwrap();

        assert_eq!(signed, include_str!("../../testdata/signed_transfer_ml_dsa.txt").trim());
        assert!(NearChainSigner.sign_transfer(&transfer_input("ed25519:8vUkjKNYjhBASno1gW2G68kR9CRN4FBH8LTkCBVKUMaT"), &private_key[..32]).is_err());
    }

    // Tests taken from https://github.com/trustwallet/wallet-core/blob/master/tests/chains/NEAR/SignerTests.cpp
    #[test]
    fn test_sign_near_transfer() {
        let private_key = decode_base58(PRIVATE_KEY).unwrap();

        let input = SignerInput::new(
            TransactionLoadInput::mock_near("test.near", "whatever.near", "1", 1, "244ZQ9cgj3CQ6bWBdytfrJMuMQ1jdXLFGnr4HhvtCTnM"),
            TransactionFee::new_from_fee(0.into(), AssetId::from_chain(Chain::Near)),
        );

        let signed = NearChainSigner.sign_transfer(&input, &private_key[..32]).unwrap();

        assert_eq!(
            signed,
            "CQAAAHRlc3QubmVhcgCRez0mjUtY9/7BsVC9aNab4+5dTMOYVeNBU4Rlu3eGDQEAAAAAAAAADQAAAHdoYXRldmVyLm5lYXIPpHP9JpAd8pa+atxMxN800EDvokNSJLaYaRDmMML+9gEAAAADAQAAAAAAAAAAAAAAAAAAAACWmoMzIYbul1Xkg5MlUlgG4Ymj0tK7S0dg6URD6X4cTyLe7vAFmo6XExAO2m4ZFE2n6KDvflObIHCLodjQIb0B"
        );
    }

    #[test]
    fn test_sign_near_token_transfer() {
        let private_key = decode_base58(PRIVATE_KEY).unwrap();
        let input = SignerInput::mock_near_token_transfer(Some("invoice-1"), TransactionFee::new_from_fee(0.into(), AssetId::from_chain(Chain::Near)));

        let signed = NearChainSigner.sign_token_transfer(&input, &private_key[..32]).unwrap();
        assert_eq!(
            signed,
            "CQAAAHRlc3QubmVhcgCRez0mjUtY9/7BsVC9aNab4+5dTMOYVeNBU4Rlu3eGDQEAAAAAAAAAFgAAAHVzZHQudGV0aGVyLXRva2VuLm5lYXIPpHP9JpAd8pa+atxMxN800EDvokNSJLaYaRDmMML+9gEAAAACCwAAAGZ0X3RyYW5zZmVyRQAAAHsicmVjZWl2ZXJfaWQiOiJyZWNlaXZlci5uZWFyIiwiYW1vdW50IjoiMTAwMDAwMCIsIm1lbW8iOiJpbnZvaWNlLTEifQDgV+tIGwAAAQAAAAAAAAAAAAAAAAAAAAB6kapBZJavaSGAEX6IpNv5yB3d6ANBCaEe5nAfYcvUbfJaiBiOjnaSGRbfqNoZ/g9RVbt89nL4yiI8S2owwPYM"
        );
    }

    #[test]
    fn test_sign_near_token_transfer_with_registration() {
        let private_key = decode_base58(PRIVATE_KEY).unwrap();
        let fee = TransactionFee::new_from_fee_with_option(0.into(), FeeOption::TokenAccountCreation, 1_250_000_000_000_000_000_000u128.into(), AssetId::from_chain(Chain::Near));
        let input = SignerInput::mock_near_token_transfer(None, fee);

        let signed = NearChainSigner.sign_token_transfer(&input, &private_key[..32]).unwrap();
        assert_eq!(
            signed,
            "CQAAAHRlc3QubmVhcgCRez0mjUtY9/7BsVC9aNab4+5dTMOYVeNBU4Rlu3eGDQEAAAAAAAAAFgAAAHVzZHQudGV0aGVyLXRva2VuLm5lYXIPpHP9JpAd8pa+atxMxN800EDvokNSJLaYaRDmMML+9gIAAAACDwAAAHN0b3JhZ2VfZGVwb3NpdDcAAAB7ImFjY291bnRfaWQiOiJyZWNlaXZlci5uZWFyIiwicmVnaXN0cmF0aW9uX29ubHkiOnRydWV9AOBX60gbAAAAAEhWNxk8w0MAAAAAAAAAAgsAAABmdF90cmFuc2ZlcjIAAAB7InJlY2VpdmVyX2lkIjoicmVjZWl2ZXIubmVhciIsImFtb3VudCI6IjEwMDAwMDAifQDgV+tIGwAAAQAAAAAAAAAAAAAAAAAAAAAF1xK8j272al+nh0udGu4ZaHIQcYt+UCFh7epCChVcDrJwWynGfpwPq2be54erTHM42SQI+l+wy/uBPMEXVUoK"
        );
    }
}
