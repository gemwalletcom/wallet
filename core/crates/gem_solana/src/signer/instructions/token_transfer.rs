use primitives::{Asset, SignerError, SignerInput, SolanaTokenProgramId};

use crate::{
    Instruction, Pubkey, SolanaTokenProgramIdExt,
    instructions::{
        associated_token::{create_associated_token_account_idempotent_with_address, get_associated_token_address_with_program_id},
        memo::memo,
        token::transfer_checked_with_program_id,
    },
    signer::{instructions::reference_accounts, transaction},
};

pub(in crate::signer) fn token_transfer(input: &SignerInput, sender: Pubkey) -> Result<Vec<Instruction>, SignerError> {
    let asset = input.input_type.get_asset();
    let token_program_id = token_program_id(input)?;
    let mint = Pubkey::from_base58(asset.id.get_token_id()?).map_err(SignerError::from_display)?;
    let decimals = token_decimals(asset)?;
    let amount = input.value_as_u64()?;

    spl_transfer_checked(input, sender, mint, amount, decimals, token_program_id)
}

pub(in crate::signer::instructions) fn spl_transfer_checked(input: &SignerInput, sender: Pubkey, mint: Pubkey, amount: u64, decimals: u8, token_program_id: Pubkey) -> Result<Vec<Instruction>, SignerError> {
    let sender_token_address = input.metadata.get_sender_token_address()?.ok_or_else(|| SignerError::invalid_input("missing sender token address"))?;
    let sender_token_address = Pubkey::from_base58(&sender_token_address).map_err(SignerError::from_display)?;

    let mut instructions = transaction::compute_budget_instructions(&input.fee)?;
    let recipient = Pubkey::from_base58(&input.destination_address).map_err(SignerError::from_display)?;
    let recipient_token_address = get_associated_token_address_with_program_id(&recipient, &mint, &token_program_id)?;
    if input.metadata.get_recipient_token_address()? != Some(recipient_token_address.to_base58()) {
        instructions.push(create_associated_token_account_idempotent_with_address(&sender, &recipient_token_address, &recipient, &mint, &token_program_id));
    }

    if let Some(memo_text) = input.get_memo() {
        instructions.push(memo(memo_text, &[]));
    }
    let instruction = transfer_checked_with_program_id(&sender_token_address, &mint, &recipient_token_address, &sender, amount, decimals, &token_program_id);
    instructions.push(Instruction {
        accounts: instruction.accounts.into_iter().chain(reference_accounts(input)?).collect(),
        ..instruction
    });
    Ok(instructions)
}

fn token_program_id(input: &SignerInput) -> Result<Pubkey, SignerError> {
    let asset = input.input_type.get_asset();
    let asset_program = SolanaTokenProgramId::from_asset_type(&asset.asset_type).ok_or_else(|| SignerError::invalid_input(format!("unsupported Solana token type: {:?}", asset.asset_type)))?;
    if let Some(metadata_program) = input.metadata.get_solana_token_program_id().map_err(SignerError::from_display)?
        && metadata_program != asset_program
    {
        return Err(SignerError::invalid_input("Solana token program metadata does not match asset type"));
    }
    Ok(asset_program.program_id())
}

fn token_decimals(asset: &Asset) -> Result<u8, SignerError> {
    u8::try_from(asset.decimals).map_err(|_| SignerError::invalid_input("invalid Solana token decimals"))
}

#[cfg(test)]
mod tests {
    use crate::signer::{SolanaChainSigner, testkit::*};
    use crate::{
        Pubkey,
        instructions::{
            associated_token::get_associated_token_address_with_program_id,
            program_ids::{SOLANA_ASSOCIATED_TOKEN_ACCOUNT_PROGRAM_ID, SOLANA_MEMO_PROGRAM_ID, SOLANA_TOKEN_2022_PROGRAM_ID, SOLANA_TOKEN_PROGRAM_ID, token_2022_program, token_program},
        },
    };
    use num_bigint::BigUint;
    use primitives::testkit::signer_mock::{TEST_PRIVATE_KEY, TEST_PRIVATE_KEY_SOLANA_ADDRESS};
    use primitives::{Asset, AssetId, AssetType, Chain, ChainSigner, GasPriceType, SignerInput, SolanaTokenProgramId, TransactionFee, TransactionInputType, TransactionLoadInput, TransactionLoadMetadata};

    fn transfer_checked_data(amount: u64, decimals: u8) -> Vec<u8> {
        let mut data = vec![12];
        data.extend_from_slice(&amount.to_le_bytes());
        data.push(decimals);
        data
    }

    fn recipient_token_address(token_program_id: &Pubkey) -> Pubkey {
        let mint = Pubkey::from_base58(Asset::mock_spl_token().id.get_token_id().unwrap()).unwrap();
        get_associated_token_address_with_program_id(&Pubkey::from_base58(TEST_RECIPIENT).unwrap(), &mint, token_program_id).unwrap()
    }

    #[test]
    fn test_sign_token_transfer() {
        let signer = SolanaChainSigner;
        let input = SignerInput::mock_with_input_type(
            TransactionInputType::Transfer { asset: Asset::mock_spl_token() },
            TEST_PRIVATE_KEY_SOLANA_ADDRESS,
            TEST_RECIPIENT,
            "123456",
            TransactionLoadMetadata::mock_solana_transfer(Some(TEST_SENDER_TOKEN_ADDRESS), None, Some(SolanaTokenProgramId::Token), &[]),
        );

        let result = signer.sign_token_transfer(&input, &TEST_PRIVATE_KEY).unwrap();

        let transaction = crate::decode_transaction(&result).unwrap();
        assert_eq!(
            (0..transaction.instructions().len()).map(|index| program_id(&transaction, index)).collect::<Vec<_>>(),
            vec![SOLANA_ASSOCIATED_TOKEN_ACCOUNT_PROGRAM_ID, SOLANA_TOKEN_PROGRAM_ID]
        );
        assert_eq!(transaction.instructions()[0].data, vec![1]);
        assert_eq!(account_key(&transaction, 0, 1), recipient_token_address(&token_program()));
        assert_eq!(account_key(&transaction, 1, 2), recipient_token_address(&token_program()));
        assert_eq!(transaction.instructions()[1].data, transfer_checked_data(123456, 6));

        let spl2022_asset = Asset::new(
            AssetId::from_token(Chain::Solana, Asset::mock_spl_token().id.get_token_id().unwrap()),
            "Token 2022".to_string(),
            "T22".to_string(),
            6,
            AssetType::SPL2022,
        );
        let input = SignerInput::mock_with_input_type(
            TransactionInputType::Transfer { asset: spl2022_asset },
            TEST_PRIVATE_KEY_SOLANA_ADDRESS,
            TEST_RECIPIENT,
            "7",
            TransactionLoadMetadata::mock_solana_transfer(Some(TEST_SENDER_TOKEN_ADDRESS), Some(&recipient_token_address(&token_2022_program()).to_base58()), Some(SolanaTokenProgramId::Token2022), &[]),
        );

        let result = signer.sign_token_transfer(&input, &TEST_PRIVATE_KEY).unwrap();

        let transaction = crate::decode_transaction(&result).unwrap();
        assert_eq!(transaction.instructions().len(), 1);
        assert_eq!(program_id(&transaction, 0), SOLANA_TOKEN_2022_PROGRAM_ID);
        assert_eq!(transaction.instructions()[0].data, transfer_checked_data(7, 6));

        let mismatched_asset = Asset::mock_spl_token();
        let input = SignerInput::mock_with_input_type(
            TransactionInputType::Transfer { asset: mismatched_asset },
            TEST_PRIVATE_KEY_SOLANA_ADDRESS,
            TEST_RECIPIENT,
            "7",
            TransactionLoadMetadata::mock_solana_transfer(Some(TEST_SENDER_TOKEN_ADDRESS), Some(TEST_SENDER_TOKEN_ADDRESS), Some(SolanaTokenProgramId::Token2022), &[]),
        );
        assert_eq!(
            signer.sign_token_transfer(&input, &TEST_PRIVATE_KEY).unwrap_err().to_string(),
            "Invalid input: Solana token program metadata does not match asset type"
        );

        let input = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::mock_spl_token() },
            sender_address: TEST_PRIVATE_KEY_SOLANA_ADDRESS.to_string(),
            sender_public_key: None,
            destination_address: TEST_RECIPIENT.to_string(),
            value: BigUint::from(123456u64),
            gas_price: GasPriceType::regular(0),
            memo: Some("token memo".to_string()),
            is_max_value: false,
            metadata: TransactionLoadMetadata::mock_solana_transfer(Some(TEST_SENDER_TOKEN_ADDRESS), Some(&recipient_token_address(&token_program()).to_base58()), Some(SolanaTokenProgramId::Token), &[]),
        };
        let input = SignerInput::new(input, TransactionFee::mock());
        let result = signer.sign_token_transfer(&input, &TEST_PRIVATE_KEY).unwrap();
        let transaction = crate::decode_transaction(&result).unwrap();
        assert_eq!(
            (0..transaction.instructions().len()).map(|index| program_id(&transaction, index)).collect::<Vec<_>>(),
            vec![SOLANA_MEMO_PROGRAM_ID, SOLANA_TOKEN_PROGRAM_ID]
        );
        assert_eq!(transaction.instructions()[0].accounts, Vec::<u8>::new());
        assert_eq!(transaction.instructions()[0].data, b"token memo");
    }

    #[test]
    fn test_sign_token_transfer_pays_the_recipient_associated_token_account() {
        let input = SignerInput::mock_with_input_type(
            TransactionInputType::Transfer { asset: Asset::mock_spl_token() },
            TEST_PRIVATE_KEY_SOLANA_ADDRESS,
            TEST_RECIPIENT,
            "123456",
            TransactionLoadMetadata::mock_solana_transfer(Some(TEST_SENDER_TOKEN_ADDRESS), Some(TEST_SENDER_TOKEN_ADDRESS), Some(SolanaTokenProgramId::Token), &[]),
        );

        let transaction = crate::decode_transaction(&SolanaChainSigner.sign_token_transfer(&input, &TEST_PRIVATE_KEY).unwrap()).unwrap();

        assert_eq!(
            (0..transaction.instructions().len()).map(|index| program_id(&transaction, index)).collect::<Vec<_>>(),
            vec![SOLANA_ASSOCIATED_TOKEN_ACCOUNT_PROGRAM_ID, SOLANA_TOKEN_PROGRAM_ID]
        );
        assert_eq!(account_key(&transaction, 0, 1), recipient_token_address(&token_program()));
        assert_eq!(account_key(&transaction, 1, 2), recipient_token_address(&token_program()));
    }

    #[test]
    fn test_sign_payment_references() {
        let references = ["82ZJ7nbGpixjeDCmEhUcmwXYfvurzAgGdtSMuHnUgyny", "7GUcQZQwHHa9GBPhVq7v2LArSsp5VmGXV5zXnQ8Q7N3a"];
        let metadata = TransactionLoadMetadata::mock_solana_transfer(Some(TEST_SENDER_TOKEN_ADDRESS), Some(&recipient_token_address(&token_program()).to_base58()), Some(SolanaTokenProgramId::Token), &references);
        let input = TransactionLoadInput {
            input_type: TransactionInputType::Transfer { asset: Asset::mock_spl_token() },
            sender_address: TEST_PRIVATE_KEY_SOLANA_ADDRESS.to_string(),
            sender_public_key: None,
            destination_address: TEST_RECIPIENT.to_string(),
            value: BigUint::from(123456u64),
            gas_price: GasPriceType::regular(0),
            memo: Some("order".to_string()),
            is_max_value: false,
            metadata,
        };

        let result = SolanaChainSigner.sign_token_transfer(&SignerInput::new(input, TransactionFee::mock()), &TEST_PRIVATE_KEY).unwrap();
        let transaction = crate::decode_transaction(&result).unwrap();

        assert_eq!(program_id(&transaction, 0), SOLANA_MEMO_PROGRAM_ID);
        assert_eq!(program_id(&transaction, 1), SOLANA_TOKEN_PROGRAM_ID);
        assert_eq!(account_key(&transaction, 1, 4), Pubkey::from_base58(references[0]).unwrap());
        assert_eq!(account_key(&transaction, 1, 5), Pubkey::from_base58(references[1]).unwrap());
    }
}
