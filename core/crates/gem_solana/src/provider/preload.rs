use async_trait::async_trait;
use chain_traits::{ChainTransactionLoad, TransactionFeeOperation};
use futures::TryFutureExt;
use std::error::Error;

use crate::constants::{DEFAULT_GAS_LIMIT, DEFAULT_SWAP_GAS_LIMIT};
use crate::provider::preload_mapper::{calculate_fee_rates, calculate_transaction_fee, map_token_account_address, swap_token_accounts};
use gem_client::Client;
use primitives::{FeeRate, SolanaNftStandard, SolanaTokenProgramId, TransactionInputType, TransactionLoadData, TransactionLoadInput, TransactionLoadMetadata, TransactionPreloadInput};

use crate::{
    METAPLEX_CORE_PROGRAM, SolanaTokenProgramIdExt, get_token_program_id_by_address,
    metaplex::metadata::Metadata,
    metaplex_core,
    models::AccountData,
    rpc::{SolanaClient, SolanaProvider},
    token_account::get_token_account,
};

struct SolanaNftPreload {
    token_program: Option<SolanaTokenProgramId>,
    standard: SolanaNftStandard,
}

#[cfg(feature = "rpc")]
#[async_trait]
impl<C: Client + Clone> ChainTransactionLoad for SolanaProvider<C> {
    fn transaction_fee_estimate_units(&self, operation: TransactionFeeOperation) -> Option<u64> {
        Some(match operation {
            TransactionFeeOperation::Transfer | TransactionFeeOperation::TokenTransfer => DEFAULT_GAS_LIMIT as u64,
            TransactionFeeOperation::Swap => DEFAULT_SWAP_GAS_LIMIT as u64,
        })
    }

    async fn get_transaction_preload(&self, input: TransactionPreloadInput) -> Result<TransactionLoadMetadata, Box<dyn Error + Sync + Send>> {
        let TransactionPreloadInput {
            input_type,
            sender_address,
            destination_address,
            references,
        } = input;

        let sender_lookup = sender_address.as_str();

        let (mint, token_program, nft) = match &input_type {
            TransactionInputType::TransferNft { nft_asset, .. } => {
                let SolanaNftPreload { token_program, standard } = self.detect_solana_nft(&nft_asset.token_id).await?;
                (token_program.is_some().then_some(nft_asset.token_id.as_str()), token_program, Some(standard))
            }
            TransactionInputType::Swap { .. } => (None, None, None),
            _ => {
                let source = input_type.get_asset();
                (source.id.token_id.as_deref(), SolanaTokenProgramId::from_asset_type(&source.asset_type), None)
            }
        };

        let sender_token_future = async {
            match mint {
                Some(mint) => self.get_token_accounts_by_mint(sender_lookup, mint).await.map(map_token_account_address),
                None => Ok(None),
            }
        };
        let recipient_token_future = async {
            let Some((mint, token_program)) = mint.zip(token_program.as_ref()) else {
                return Ok(None);
            };
            let token_program = token_program.program_id().to_base58();
            let address = get_token_account(&destination_address, mint, &token_program)?;
            let account = self.get_account_info_base64(&address).await?.value;
            Ok(token_account_address(address, account, &token_program))
        };

        let missing_token_accounts_future = async {
            let addresses = swap_token_accounts(&input_type);
            if addresses.is_empty() {
                return Ok(vec![]);
            }
            let accounts = self.get_multiple_accounts(addresses.clone()).await?.value;
            Ok(missing_token_accounts(addresses, accounts))
        };

        let destination_balance_future = async {
            match &input_type {
                TransactionInputType::Transfer { .. } | TransactionInputType::Payment { .. } => self.get_balance(&destination_address).await.map(Some),
                _ => Ok(None),
            }
        };

        let (block_hash, sender_token_address, recipient_token_address, missing_token_accounts, destination_balance) = futures::try_join!(
            self.get_latest_blockhash().err_into::<Box<dyn Error + Sync + Send>>(),
            sender_token_future.err_into(),
            recipient_token_future,
            missing_token_accounts_future,
            destination_balance_future.err_into()
        )?;

        if let TransactionInputType::TransferNft { .. } = input_type
            && mint.is_some()
            && sender_token_address.is_none()
        {
            return Err("sender does not own Solana NFT token account".into());
        }

        Ok(TransactionLoadMetadata::Solana {
            sender_token_address,
            recipient_token_address,
            token_program,
            nft,
            block_hash: block_hash.value.blockhash,
            references,
            is_destination_address_exist: destination_balance.map(|balance| balance.value > 0),
            missing_token_accounts,
        })
    }

    async fn get_transaction_load(&self, input: TransactionLoadInput) -> Result<TransactionLoadData, Box<dyn Error + Sync + Send>> {
        let metadata = &input.metadata;
        let fee = calculate_transaction_fee(
            &input.input_type,
            &input.gas_price,
            metadata.get_recipient_token_address()?,
            metadata.get_solana_token_program_id()?.as_ref(),
            metadata.get_solana_missing_token_accounts()?,
        );
        Ok(TransactionLoadData { fee, metadata: input.metadata })
    }

    async fn get_transaction_fee_rates(&self, input_type: TransactionInputType) -> Result<Vec<FeeRate>, Box<dyn Error + Sync + Send>> {
        let prioritization_fees = self.get_recent_prioritization_fees().await?;
        Ok(calculate_fee_rates(&input_type, &prioritization_fees))
    }
}

fn missing_token_accounts(addresses: Vec<String>, accounts: Vec<Option<AccountData>>) -> Vec<String> {
    addresses
        .into_iter()
        .zip(accounts)
        .filter(|(_, account)| account.as_ref().is_none_or(|account| get_token_program_id_by_address(&account.owner).is_none()))
        .map(|(address, _)| address)
        .collect()
}

fn token_account_address(address: String, account: Option<AccountData>, token_program: &str) -> Option<String> {
    account.filter(|account| account.owner == token_program).map(|_| address)
}

#[cfg(feature = "rpc")]
impl<C: Client + Clone> SolanaClient<C> {
    async fn detect_solana_nft(&self, mint: &str) -> Result<SolanaNftPreload, Box<dyn Error + Sync + Send>> {
        let (account, metadata) = futures::join!(self.get_account_info_base64(mint), self.get_metaplex_metadata(mint));
        let account = account?.value.ok_or("Solana NFT account not found")?;
        if account.owner == METAPLEX_CORE_PROGRAM {
            let data = account.data.first().ok_or("missing Metaplex Core asset data")?;
            let collection = metaplex_core::decode_asset(data)?.collection().map(|pubkey| pubkey.to_base58());
            return Ok(SolanaNftPreload {
                token_program: None,
                standard: SolanaNftStandard::Core { collection },
            });
        }
        let token_program = get_token_program_id_by_address(&account.owner).ok_or_else(|| format!("unsupported Solana NFT owner program: {}", account.owner))?;
        let standard = match metadata.ok().filter(Metadata::is_programmable) {
            Some(metadata) => SolanaNftStandard::ProgrammableNonFungible {
                rule_set: metadata.rule_set().map(|pubkey| pubkey.to_base58()),
            },
            None => SolanaNftStandard::NonFungible,
        };
        Ok(SolanaNftPreload {
            token_program: Some(token_program),
            standard,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SYSTEM_PROGRAM_ID, TOKEN_PROGRAM, TOKEN_PROGRAM_2022};

    #[test]
    fn test_missing_token_accounts() {
        let addresses = ["token", "token_2022", "funded", "absent"].map(String::from).to_vec();
        let account = |owner: &str| Some(AccountData { data: vec![], owner: owner.to_string() });

        assert_eq!(
            missing_token_accounts(addresses, vec![account(TOKEN_PROGRAM), account(TOKEN_PROGRAM_2022), account(SYSTEM_PROGRAM_ID), None]),
            vec!["funded", "absent"]
        );
    }

    #[test]
    fn test_token_account_address_counts_only_accounts_the_token_program_owns() {
        let account = |owner: &str| AccountData { data: vec![], owner: owner.to_string() };
        let address = "Ffeie177PRngys3SwNH44AYdT9yExm63GAmTXHdmL1k1".to_string();

        assert_eq!(token_account_address(address.clone(), Some(account(TOKEN_PROGRAM)), TOKEN_PROGRAM), Some(address.clone()));
        assert_eq!(token_account_address(address.clone(), Some(account(SYSTEM_PROGRAM_ID)), TOKEN_PROGRAM), None);
        assert_eq!(token_account_address(address.clone(), Some(account(TOKEN_PROGRAM_2022)), TOKEN_PROGRAM), None);
        assert_eq!(token_account_address(address, None, TOKEN_PROGRAM), None);
    }
}

#[cfg(all(test, feature = "chain_integration_tests"))]
mod chain_integration_tests {
    use super::*;
    use crate::{
        BLOCKHASH_SET_AT_SIGNING, Pubkey, USDC_TOKEN_MINT,
        associated_token::create_associated_token_account_idempotent,
        encode_v0_transaction,
        instructions::program_ids::token_program,
        provider::testkit::{TEST_EMPTY_ADDRESS, create_solana_test_client},
    };
    use primitives::swap::SwapData;
    use primitives::testkit::signer_mock::TEST_SOLANA_SENDER;
    use primitives::{Asset, SwapProvider};

    #[tokio::test]
    async fn test_solana_get_transaction_fee_rates() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_solana_test_client();
        let rates = client.get_transaction_fee_rates(TransactionInputType::Transfer { asset: Asset::mock_sol() }).await?;
        assert!(rates.len() == 3);
        Ok(())
    }

    #[tokio::test]
    async fn test_get_solana_transaction_preload_transfer_sol() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_solana_test_client();
        let references = vec!["11111111111111111111111111111111".to_string()];
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::mock_sol() },
            sender_address: TEST_SOLANA_SENDER.to_string(),
            destination_address: TEST_SOLANA_SENDER.to_string(),
            references: references.clone(),
        };
        let result = client.get_transaction_preload(input).await?;

        println!("Transaction load metadata: {:?}", result);

        assert!(result.get_block_hash()?.len() == 44);
        assert!(result.get_sender_token_address()?.is_none());
        assert!(result.get_recipient_token_address()?.is_none());
        assert_eq!(result.get_solana_references()?, references);
        assert!(result.get_is_destination_address_exist()?);

        Ok(())
    }

    #[tokio::test]
    async fn test_get_solana_transaction_preload_transfer_sol_to_empty_address() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_solana_test_client();
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::mock_sol() },
            sender_address: TEST_SOLANA_SENDER.to_string(),
            destination_address: TEST_EMPTY_ADDRESS.to_string(),
            references: vec![],
        };

        let result = client.get_transaction_preload(input).await?;

        assert!(!result.get_is_destination_address_exist()?);

        Ok(())
    }

    #[tokio::test]
    async fn test_get_solana_transaction_preload_transfer_spl_token() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_solana_test_client();
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::mock_spl_token() },
            sender_address: TEST_SOLANA_SENDER.to_string(),
            destination_address: "4BgapREafMMprtU6CehRmH8LUY26PRFmGf7K4S44oSMW".to_string(),
            references: vec![],
        };

        let result = client.get_transaction_preload(input).await?;

        println!("Transaction load metadata: {:?}", result);

        assert!(result.get_block_hash()?.len() == 44);
        assert!(result.get_sender_token_address()? == Some("HEeranxp3y7kVQKVSLdZW1rUmnbs7bAtUTMu8o88Jash".to_string()));
        assert!(result.get_recipient_token_address()?.is_none());

        Ok(())
    }

    #[tokio::test]
    async fn test_get_solana_transaction_preload_swap_missing_token_accounts() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let client = create_solana_test_client();
        let owner = Pubkey::from_base58(TEST_SOLANA_SENDER)?;
        let unused_mint = Pubkey::new([3; 32]);
        let instructions = [Pubkey::from_base58(USDC_TOKEN_MINT)?, unused_mint].map(|mint| create_associated_token_account_idempotent(&owner, &owner, &mint, &token_program()).unwrap());
        let transaction = encode_v0_transaction(owner, BLOCKHASH_SET_AT_SIGNING, &instructions, &[])?;
        let input = TransactionPreloadInput {
            input_type: TransactionInputType::Swap {
                from_asset: Asset::mock_spl_token(),
                to_asset: Asset::mock_spl_token(),
                swap_data: SwapData::mock_with_provider_data(SwapProvider::Jupiter, &transaction, None),
            },
            sender_address: TEST_SOLANA_SENDER.to_string(),
            destination_address: TEST_SOLANA_SENDER.to_string(),
            references: vec![],
        };

        let result = client.get_transaction_preload(input).await?;

        assert_eq!(result.get_solana_missing_token_accounts()?, [instructions[1].accounts[1].pubkey.to_base58()]);

        Ok(())
    }
}
