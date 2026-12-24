use gem_encoding::{decode_base58, decode_base64, encode_base64};
use num_bigint::{BigInt, BigUint};
use primitives::hex;
use primitives::{AssetId, Chain, OptionStringExt, SolanaTokenProgramId, TransactionType};

use crate::models::SolanaInstruction;
use crate::{
    AccountMeta, AddressLookupTableAccount, CompiledInstruction, Instruction, MAX_TRANSACTION_SIZE, Pubkey, TransactionBuilder, VersionedTransaction,
    instructions::{
        associated_token::is_create_account_data,
        program_ids::{
            SOLANA_ASSOCIATED_TOKEN_ACCOUNT_PROGRAM_ID, SOLANA_COMPUTE_BUDGET_PROGRAM_ID, SOLANA_MEMO_PROGRAM_ID, SOLANA_SYSTEM_PROGRAM_ID, SOLANA_TOKEN_2022_PROGRAM_ID, SOLANA_TOKEN_PROGRAM_ID, associated_token_program, system_program,
            token_2022_program, token_program,
        },
        system::{assigned_account_position, is_advance_nonce_account_data, transfer_lamports},
        token::{APPROVE_CHECKED_DISCRIMINANT, APPROVE_DISCRIMINANT, CLOSE_ACCOUNT_DISCRIMINANT},
    },
};

#[cfg(feature = "signer")]
use crate::{
    encode_length_to_compact_u16_bytes,
    types::{MESSAGE_VERSION_PREFIX, OFFCHAIN_MESSAGE_PREFIX},
};

pub trait VersionedTransactionExt {
    fn account_keys_mut(&mut self) -> &mut [Pubkey];

    fn recent_blockhash_mut(&mut self) -> &mut [u8; 32];

    fn memo(&self) -> Option<String>;

    fn simple_transfer(&self, signer: &Pubkey) -> Option<SolanaTransfer>;

    fn transaction_type(&self) -> TransactionType;

    fn uses_durable_nonce(&self) -> bool;

    fn assigns_account(&self, account: &Pubkey) -> bool;

    fn token_approvals(&self, owner: &Pubkey) -> Vec<TokenApproval>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenApproval {
    pub token_account_index: u8,
    pub mint: Option<Pubkey>,
    pub spender: Option<Pubkey>,
    pub amount: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SolanaTransfer {
    pub asset_id: AssetId,
    pub recipient: String,
    pub value: BigUint,
}

pub(crate) struct OpenedTokenAccount {
    pub(crate) address: Pubkey,
    pub(crate) rent: u64,
    pub(crate) is_closed: bool,
}

impl VersionedTransactionExt for VersionedTransaction {
    fn account_keys_mut(&mut self) -> &mut [Pubkey] {
        &mut self.message_mut().account_keys
    }

    fn recent_blockhash_mut(&mut self) -> &mut [u8; 32] {
        &mut self.message_mut().recent_blockhash
    }

    fn memo(&self) -> Option<String> {
        self.instructions().iter().find_map(|instruction| {
            if self.instruction_program(instruction)?.to_base58() != SOLANA_MEMO_PROGRAM_ID {
                return None;
            }
            String::from_utf8(instruction.data.clone()).ok().non_empty()
        })
    }

    fn simple_transfer(&self, signer: &Pubkey) -> Option<SolanaTransfer> {
        decode_transfer(self, Some(signer))
    }

    fn transaction_type(&self) -> TransactionType {
        match decode_transfer(self, None) {
            Some(_) => TransactionType::Transfer,
            None => TransactionType::SmartContractCall,
        }
    }

    fn uses_durable_nonce(&self) -> bool {
        self.instructions()
            .first()
            .is_some_and(|instruction| self.instruction_program(instruction) == Some(&system_program()) && is_advance_nonce_account_data(&instruction.data))
    }

    fn assigns_account(&self, account: &Pubkey) -> bool {
        self.instructions()
            .iter()
            .any(|instruction| self.instruction_program(instruction) == Some(&system_program()) && assigned_account_position(&instruction.data).and_then(|position| self.instruction_account(instruction, position)) == Some(account))
    }

    fn token_approvals(&self, owner: &Pubkey) -> Vec<TokenApproval> {
        self.instructions().iter().filter_map(|instruction| token_approval(self, instruction, owner)).collect()
    }
}

fn decode_transfer(transaction: &VersionedTransaction, signer: Option<&Pubkey>) -> Option<SolanaTransfer> {
    let mut transfer = None;

    for instruction in transaction.instructions() {
        let program = transaction.instruction_program(instruction)?.to_base58();
        let decoded = match program.as_str() {
            SOLANA_SYSTEM_PROGRAM_ID => Some(system_transfer(transaction, instruction, signer)?),
            SOLANA_TOKEN_PROGRAM_ID | SOLANA_TOKEN_2022_PROGRAM_ID => Some(token_transfer(transaction, instruction, signer)?),
            SOLANA_ASSOCIATED_TOKEN_ACCOUNT_PROGRAM_ID | SOLANA_MEMO_PROGRAM_ID | SOLANA_COMPUTE_BUDGET_PROGRAM_ID => None,
            _ => return None,
        };
        if let Some(decoded) = decoded
            && transfer.replace(decoded).is_some()
        {
            return None;
        }
    }

    transfer
}

fn authorized(account: &Pubkey, signer: Option<&Pubkey>) -> bool {
    match signer {
        Some(signer) => account == signer,
        None => true,
    }
}

fn system_transfer(transaction: &VersionedTransaction, instruction: &CompiledInstruction, signer: Option<&Pubkey>) -> Option<SolanaTransfer> {
    let data: &[u8; 12] = instruction.data.as_slice().try_into().ok()?;
    (data[..4] == 2u32.to_le_bytes()).then_some(())?;
    authorized(transaction.instruction_account(instruction, 0)?, signer).then_some(())?;
    let recipient = transaction.instruction_account(instruction, 1)?;
    Some(SolanaTransfer {
        asset_id: AssetId::from_chain(Chain::Solana),
        recipient: recipient.to_base58(),
        value: u64::from_le_bytes(data[4..].try_into().ok()?).into(),
    })
}

fn token_transfer(transaction: &VersionedTransaction, instruction: &CompiledInstruction, signer: Option<&Pubkey>) -> Option<SolanaTransfer> {
    let data: &[u8; 10] = instruction.data.as_slice().try_into().ok()?;
    (data[0] == 12).then_some(())?;
    authorized(transaction.instruction_account(instruction, 3)?, signer).then_some(())?;
    let mint = transaction.instruction_account(instruction, 1)?;
    let token_account = transaction.instruction_account(instruction, 2)?;
    let recipient = associated_token_owner(transaction, token_account).unwrap_or(token_account);
    Some(SolanaTransfer {
        asset_id: AssetId::from_token(Chain::Solana, &mint.to_base58()),
        recipient: recipient.to_base58(),
        value: u64::from_le_bytes(data[1..9].try_into().ok()?).into(),
    })
}

fn token_approval(transaction: &VersionedTransaction, instruction: &CompiledInstruction, owner: &Pubkey) -> Option<TokenApproval> {
    if ![token_program(), token_2022_program()].contains(transaction.instruction_program(instruction)?) {
        return None;
    }
    let (discriminant, amount) = instruction.data.split_first()?;
    let account = |position: usize| transaction.instruction_account(instruction, position).copied();
    let (mint, spender, approver) = match *discriminant {
        APPROVE_DISCRIMINANT => (None, account(1), account(2)),
        APPROVE_CHECKED_DISCRIMINANT => (account(1), account(2), account(3)),
        _ => return None,
    };
    let amount = u64::from_le_bytes(*amount.first_chunk::<8>()?);
    (approver.as_ref() == Some(owner) && amount > 0).then_some(TokenApproval {
        token_account_index: *instruction.accounts.first()?,
        mint,
        spender,
        amount,
    })
}

pub(crate) fn opened_token_accounts(transaction: &VersionedTransaction) -> Vec<OpenedTokenAccount> {
    transaction
        .instructions()
        .iter()
        .filter_map(|instruction| {
            let address = *opened_token_account(transaction, instruction)?;
            let token_program = match transaction.instruction_account(instruction, 5) {
                Some(program) if *program == token_program() => SolanaTokenProgramId::Token,
                _ => SolanaTokenProgramId::Token2022,
            };
            Some(OpenedTokenAccount {
                address,
                rent: token_program.account_rent(),
                is_closed: transaction.instructions().iter().any(|instruction| closed_token_account(transaction, instruction) == Some(&address)),
            })
        })
        .collect()
}

pub(crate) fn transferred_lamports(transaction: &VersionedTransaction) -> BigInt {
    transaction
        .instructions()
        .iter()
        .take_while(|instruction| closed_token_account(transaction, instruction).is_none())
        .filter(|instruction| transaction.instruction_program(instruction) == Some(&system_program()))
        .filter_map(|instruction| transfer_lamports(&instruction.data))
        .map(BigInt::from)
        .sum()
}

fn associated_token_owner<'a>(transaction: &'a VersionedTransaction, token_account: &Pubkey) -> Option<&'a Pubkey> {
    let instruction = transaction.instructions().iter().find(|instruction| opened_token_account(transaction, instruction) == Some(token_account))?;
    transaction.instruction_account(instruction, 2)
}

fn opened_token_account<'a>(transaction: &'a VersionedTransaction, instruction: &CompiledInstruction) -> Option<&'a Pubkey> {
    let program = transaction.instruction_program(instruction)?;
    (*program == associated_token_program() && is_create_account_data(&instruction.data)).then(|| transaction.instruction_account(instruction, 1))?
}

fn closed_token_account<'a>(transaction: &'a VersionedTransaction, instruction: &CompiledInstruction) -> Option<&'a Pubkey> {
    let program = transaction.instruction_program(instruction)?;
    ([token_program(), token_2022_program()].contains(program) && instruction.data == [CLOSE_ACCOUNT_DISCRIMINANT]).then(|| transaction.instruction_account(instruction, 0))?
}

pub fn try_decode_transaction(transaction_base64: &str) -> Option<VersionedTransaction> {
    let data = decode_base64(transaction_base64).ok()?;
    try_decode_transaction_bytes(&data)
}

pub(crate) fn try_decode_transaction_bytes(transaction: &[u8]) -> Option<VersionedTransaction> {
    let decoded = VersionedTransaction::deserialize_with_version(transaction).ok()?;
    (decoded.serialize().ok()? == transaction).then_some(decoded)
}

#[cfg(feature = "signer")]
pub(crate) fn is_transaction_bytes(transaction: &[u8]) -> bool {
    is_versioned_message(transaction) || try_decode_transaction_bytes(transaction).is_some() || try_decode_legacy_message(transaction).is_some()
}

#[cfg(feature = "signer")]
fn is_versioned_message(payload: &[u8]) -> bool {
    payload.first().is_some_and(|prefix| (MESSAGE_VERSION_PREFIX..OFFCHAIN_MESSAGE_PREFIX).contains(prefix)) && std::str::from_utf8(payload).is_err()
}

#[cfg(feature = "signer")]
fn try_decode_legacy_message(message: &[u8]) -> Option<VersionedTransaction> {
    const SIGNATURE_LENGTH: usize = 64;

    let signature_count = *message.first()? as usize;
    let mut transaction = encode_length_to_compact_u16_bytes(signature_count).ok()?;
    transaction.resize(transaction.len() + signature_count * SIGNATURE_LENGTH, 0);
    transaction.extend_from_slice(message);

    let decoded = VersionedTransaction::deserialize_with_version(&transaction).ok()?;
    (decoded.serialize_message().ok()? == message).then_some(decoded)
}

pub fn decode_transaction(transaction_base64: &str) -> Result<VersionedTransaction, String> {
    try_decode_transaction(transaction_base64).ok_or_else(|| "failed to decode transaction".to_string())
}

pub fn try_decode_blockhash(blockhash: &str) -> Option<[u8; 32]> {
    decode_base58(blockhash).ok()?.try_into().ok()
}

pub const BLOCKHASH_SET_AT_SIGNING: [u8; 32] = [0; 32];

pub fn encode_v0_transaction(payer: Pubkey, recent_blockhash: [u8; 32], instructions: &[Instruction], lookup_tables: &[AddressLookupTableAccount]) -> Result<String, String> {
    let transaction = TransactionBuilder::build_v0_transaction(payer, recent_blockhash, instructions, lookup_tables).map_err(|err| format!("Solana transaction error: {err}"))?;
    let bytes = transaction.serialize().map_err(|err| format!("Solana transaction error: {err}"))?;
    if bytes.len() > MAX_TRANSACTION_SIZE {
        return Err(format!("Solana transaction size {} exceeds maximum of {MAX_TRANSACTION_SIZE} bytes", bytes.len()));
    }
    Ok(encode_base64(&bytes))
}

pub trait InstructionDataDecoder {
    fn decode(data: &str) -> Result<Vec<u8>, String>;
}

pub struct Base64InstructionData;

impl InstructionDataDecoder for Base64InstructionData {
    fn decode(data: &str) -> Result<Vec<u8>, String> {
        decode_base64(data).map_err(|err| err.to_string())
    }
}

pub struct HexInstructionData;

impl InstructionDataDecoder for HexInstructionData {
    fn decode(data: &str) -> Result<Vec<u8>, String> {
        hex::decode(data).map_err(|err| err.to_string())
    }
}

pub fn decode_instruction<D: InstructionDataDecoder>(instruction: SolanaInstruction) -> Result<Instruction, String> {
    let program_id = Pubkey::from_base58(&instruction.program_id).map_err(|err| format!("Invalid Solana address {}: {err}", instruction.program_id))?;
    let accounts = instruction
        .accounts
        .into_iter()
        .map(|account| {
            Ok(AccountMeta {
                pubkey: Pubkey::from_base58(&account.pubkey).map_err(|err| format!("Invalid Solana address {}: {err}", account.pubkey))?,
                is_signer: account.is_signer,
                is_writable: account.is_writable,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    Ok(Instruction {
        program_id,
        accounts,
        data: D::decode(&instruction.data)?,
    })
}

pub fn decode_instructions<D: InstructionDataDecoder>(instructions: Vec<SolanaInstruction>) -> Result<Vec<Instruction>, String> {
    instructions.into_iter().map(decode_instruction::<D>).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{mock_transaction, mock_transaction_with_accounts};
    #[cfg(feature = "signer")]
    use crate::{signer::testkit::SINGLE_SIG_TX, testkit::mock_legacy_transaction};

    #[test]
    fn test_try_decode_blockhash() {
        assert!(try_decode_blockhash("BZcyEKqjBNG5bEY6i5ev6PfPTgDSB9LwovJE1hJfJoHF").is_some());
        assert!(try_decode_blockhash("invalid blockhash").is_none());
        assert!(try_decode_blockhash("1111111111111111111111111111111").is_none());
    }

    #[test]
    fn test_transaction_type() {
        let payer = Pubkey::new([1; 32]);
        let source = Pubkey::new([2; 32]);
        let mint = Pubkey::new([3; 32]);
        let destination = Pubkey::new([4; 32]);
        let account_keys = vec![payer, source, mint, destination, Pubkey::from_base58(SOLANA_TOKEN_PROGRAM_ID).unwrap(), Pubkey::from_base58(SOLANA_MEMO_PROGRAM_ID).unwrap()];
        let mut transfer_data = vec![12];
        transfer_data.extend_from_slice(&19_000_000u64.to_le_bytes());
        transfer_data.push(6);
        let mut legacy_transfer_data = vec![3];
        legacy_transfer_data.extend_from_slice(&19_000_000u64.to_le_bytes());
        let transfer_instruction = CompiledInstruction::mock(4, vec![1, 2, 3, 0], transfer_data);
        let memo_instruction = CompiledInstruction::mock(5, vec![], b"payment memo".to_vec());
        let transfer = mock_transaction_with_accounts(account_keys.clone(), vec![transfer_instruction.clone(), memo_instruction]);
        let truncated_transfer = mock_transaction(&[(SOLANA_TOKEN_PROGRAM_ID, vec![12])]);
        let legacy_transfer = mock_transaction_with_accounts(account_keys.clone(), vec![CompiledInstruction::mock(4, vec![1, 3, 0], legacy_transfer_data)]);
        let ambiguous = mock_transaction_with_accounts(account_keys, vec![transfer_instruction.clone(), transfer_instruction]);
        let contract_call = mock_transaction(&[("BPFLoaderUpgradeab1e11111111111111111111111", vec![1])]);

        assert_eq!(transfer.transaction_type(), TransactionType::Transfer);
        assert_eq!(transfer.memo().as_deref(), Some("payment memo"));
        assert_eq!(truncated_transfer.transaction_type(), TransactionType::SmartContractCall);
        assert_eq!(legacy_transfer.transaction_type(), TransactionType::SmartContractCall);
        assert_eq!(ambiguous.transaction_type(), TransactionType::SmartContractCall);
        assert_eq!(contract_call.transaction_type(), TransactionType::SmartContractCall);
    }

    #[test]
    fn test_assigns_account() {
        let wallet = Pubkey::new([1; 32]);
        let new_account = Pubkey::new([2; 32]);
        let assigns_wallet = |discriminant: u8, accounts: &[Pubkey]| {
            let mut builder = TransactionBuilder::new(wallet, [7; 32]);
            builder.add_instruction(Instruction {
                program_id: system_program(),
                accounts: accounts.iter().copied().map(AccountMeta::new_signer_writable).collect(),
                data: [vec![discriminant, 0, 0, 0], vec![9; 48]].concat(),
            });
            builder.build().unwrap().assigns_account(&wallet)
        };

        assert!(assigns_wallet(1, &[wallet]));
        assert!(assigns_wallet(13, &[wallet, new_account]));
        assert!(assigns_wallet(0, &[new_account, wallet]));

        assert!(!assigns_wallet(1, &[new_account]), "an account the dapp creates is not the wallet");
        assert!(!assigns_wallet(13, &[new_account, wallet]), "the wallet only pays for the new account");
        assert!(!assigns_wallet(0, &[wallet, new_account]), "the wallet only pays for the new account");
        assert!(!assigns_wallet(2, &[wallet, new_account]), "a transfer assigns nothing");
        assert!(!assigns_wallet(1, &[]), "an instruction without its account assigns nothing");
    }

    #[test]
    fn test_token_approvals() {
        let [wallet, token_account, mint, spender] = [1, 2, 3, 4].map(|byte| Pubkey::new([byte; 32]));
        let approvals = |discriminant: u8, accounts: Vec<u8>| {
            let instruction = CompiledInstruction::mock(4, accounts, vec![discriminant, 100, 0, 0, 0, 0, 0, 0, 0]);
            let transaction = mock_transaction_with_accounts(vec![wallet, token_account, mint, spender, token_program()], vec![instruction]);
            transaction.token_approvals(&wallet).into_iter().map(|approval| (approval.mint, approval.spender, approval.amount)).collect::<Vec<_>>()
        };

        assert_eq!(approvals(4, vec![1, 3, 0]), vec![(None, Some(spender), 100)]);
        assert_eq!(approvals(13, vec![1, 2, 3, 0]), vec![(Some(mint), Some(spender), 100)]);
        assert_eq!(approvals(4, vec![1, 3, 2]), vec![], "another account approves");
        assert_eq!(approvals(3, vec![1, 3, 0]), vec![], "a transfer");
    }

    #[test]
    fn test_simple_token_transfer() {
        let payer = Pubkey::new([1; 32]);
        let source = Pubkey::new([2; 32]);
        let mint = Pubkey::new([3; 32]);
        let token_account = Pubkey::new([4; 32]);
        let recipient = Pubkey::new([5; 32]);
        let account_keys = vec![
            payer,
            source,
            mint,
            token_account,
            recipient,
            Pubkey::from_base58(SOLANA_ASSOCIATED_TOKEN_ACCOUNT_PROGRAM_ID).unwrap(),
            Pubkey::from_base58(SOLANA_TOKEN_PROGRAM_ID).unwrap(),
        ];
        let mut transfer_data = vec![12];
        transfer_data.extend_from_slice(&19_000_000u64.to_le_bytes());
        transfer_data.push(6);
        let instructions = vec![CompiledInstruction::mock(5, vec![0, 3, 4, 2], vec![1]), CompiledInstruction::mock(6, vec![1, 2, 3, 0], transfer_data)];
        let transaction = mock_transaction_with_accounts(account_keys.clone(), instructions.clone());
        let ambiguous = mock_transaction_with_accounts(account_keys.clone(), vec![instructions[1].clone(), instructions[1].clone()]);
        let create_instructions = [vec![], vec![0], vec![1]].map(|data| {
            let instructions = vec![CompiledInstruction::mock(instructions[0].program_id_index, instructions[0].accounts.clone(), data), instructions[1].clone()];
            mock_transaction_with_accounts(account_keys.clone(), instructions)
        });

        let transfer = transaction.simple_transfer(&payer).unwrap();
        assert_eq!(transfer.asset_id, AssetId::from_token(Chain::Solana, &mint.to_base58()));
        assert_eq!(transfer.recipient, recipient.to_base58());
        assert_eq!(transfer.value, BigUint::from(19_000_000u64));
        assert_eq!(ambiguous.simple_transfer(&payer), None);
        assert_eq!(transaction.simple_transfer(&Pubkey::new([9; 32])), None);
        for transaction in create_instructions {
            assert_eq!(transaction.simple_transfer(&payer).unwrap().recipient, recipient.to_base58());
        }
    }

    #[cfg(feature = "signer")]
    #[test]
    fn test_is_transaction_bytes() {
        let full_transaction = gem_encoding::decode_base64(SINGLE_SIG_TX).unwrap();
        let transaction = VersionedTransaction::deserialize_with_version(&full_transaction).unwrap();
        let mut v0_message = transaction.serialize_message().unwrap();
        let mut transaction_with_trailing_byte = full_transaction.clone();

        assert!(is_transaction_bytes(&full_transaction));
        assert!(is_transaction_bytes(&v0_message));
        assert!(is_transaction_bytes(&mock_legacy_transaction().serialize_message().unwrap()));

        transaction_with_trailing_byte.push(0);
        v0_message.push(0);
        assert!(!is_transaction_bytes(&transaction_with_trailing_byte));
        assert!(is_transaction_bytes(&v0_message));
        assert!(is_transaction_bytes(&[MESSAGE_VERSION_PREFIX | 2, 1, 2, 3]));
        assert!(is_transaction_bytes(&[OFFCHAIN_MESSAGE_PREFIX - 1]));
        assert!(!is_transaction_bytes(&[OFFCHAIN_MESSAGE_PREFIX, 1, 2, 3]));
        assert!(!is_transaction_bytes(b"hello"));
    }
}
