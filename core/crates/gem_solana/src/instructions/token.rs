use crate::{
    instructions::program_ids::token_program,
    types::{AccountMeta, Instruction, Pubkey},
};

const TRANSFER_DISCRIMINANT: u8 = 3;
const TRANSFER_CHECKED_DISCRIMINANT: u8 = 12;
pub const CLOSE_ACCOUNT_DISCRIMINANT: u8 = 9;
pub const SYNC_NATIVE_DISCRIMINANT: u8 = 17;
const APPROVE_DISCRIMINANT: u8 = 4;
pub const SET_AUTHORITY_DISCRIMINANT: u8 = 6;
const APPROVE_CHECKED_DISCRIMINANT: u8 = 13;
const BATCH_DISCRIMINANT: u8 = 255;

pub fn grants_authority_data(data: &[u8]) -> bool {
    match data.split_first() {
        Some((&BATCH_DISCRIMINANT, instructions)) => batch_grants_authority(instructions),
        Some((discriminant, _)) => matches!(*discriminant, APPROVE_DISCRIMINANT | SET_AUTHORITY_DISCRIMINANT | APPROVE_CHECKED_DISCRIMINANT),
        None => false,
    }
}

fn batch_grants_authority(mut instructions: &[u8]) -> bool {
    while let [_, length, rest @ ..] = instructions {
        let Some((instruction, next)) = rest.split_at_checked(*length as usize) else {
            return true;
        };
        if grants_authority_data(instruction) {
            return true;
        }
        instructions = next;
    }
    !instructions.is_empty()
}

pub fn transfer_checked_amount(data: &[u8]) -> Option<u64> {
    let (discriminant, amount) = data.split_first()?;
    if *discriminant != TRANSFER_CHECKED_DISCRIMINANT {
        return None;
    }
    Some(u64::from_le_bytes(*amount.first_chunk::<8>()?))
}

pub fn transfer(source: &Pubkey, destination: &Pubkey, owner: &Pubkey, amount: u64) -> Instruction {
    transfer_with_program_id(source, destination, owner, amount, &token_program())
}

fn transfer_with_program_id(source: &Pubkey, destination: &Pubkey, owner: &Pubkey, amount: u64, token_program_id: &Pubkey) -> Instruction {
    let mut data = Vec::with_capacity(9);
    data.push(TRANSFER_DISCRIMINANT);
    data.extend_from_slice(&amount.to_le_bytes());

    Instruction {
        program_id: *token_program_id,
        accounts: vec![AccountMeta::new_writable(*source), AccountMeta::new_writable(*destination), AccountMeta::new_signer(*owner)],
        data,
    }
}

pub fn transfer_checked_with_program_id(source: &Pubkey, mint: &Pubkey, destination: &Pubkey, owner: &Pubkey, amount: u64, decimals: u8, token_program_id: &Pubkey) -> Instruction {
    let mut data = Vec::with_capacity(10);
    data.push(TRANSFER_CHECKED_DISCRIMINANT);
    data.extend_from_slice(&amount.to_le_bytes());
    data.push(decimals);

    Instruction {
        program_id: *token_program_id,
        accounts: vec![AccountMeta::new_writable(*source), AccountMeta::new_readonly(*mint), AccountMeta::new_writable(*destination), AccountMeta::new_signer(*owner)],
        data,
    }
}

pub fn close_account(account: &Pubkey, destination: &Pubkey, owner: &Pubkey) -> Instruction {
    Instruction {
        program_id: token_program(),
        accounts: vec![AccountMeta::new_writable(*account), AccountMeta::new_writable(*destination), AccountMeta::new_signer(*owner)],
        data: vec![CLOSE_ACCOUNT_DISCRIMINANT],
    }
}

pub fn sync_native(account: &Pubkey) -> Instruction {
    Instruction {
        program_id: token_program(),
        accounts: vec![AccountMeta::new_writable(*account)],
        data: vec![SYNC_NATIVE_DISCRIMINANT],
    }
}

#[cfg(test)]
mod tests {
    use primitives::hex;

    use super::*;
    use crate::instructions::program_ids::token_2022_program;

    #[test]
    fn test_grants_authority_data() {
        assert!(grants_authority_data(&[APPROVE_DISCRIMINANT, 0]));
        assert!(grants_authority_data(&[SET_AUTHORITY_DISCRIMINANT, 2, 1]));
        assert!(grants_authority_data(&[APPROVE_CHECKED_DISCRIMINANT, 0]));
        assert!(!grants_authority_data(&[TRANSFER_CHECKED_DISCRIMINANT, 0]), "moving tokens hands nothing over");
        let batch = |instructions: &[&[u8]]| [&[BATCH_DISCRIMINANT], instructions.concat().as_slice()].concat();
        let (transfer, approve) = ([3, 2, TRANSFER_DISCRIMINANT, 1], [3, 2, APPROVE_DISCRIMINANT, 1]);
        assert!(!grants_authority_data(&batch(&[&transfer, &transfer])));
        assert!(grants_authority_data(&batch(&[&transfer, &approve])));
        assert!(grants_authority_data(&batch(&[&transfer, &[3, 9, TRANSFER_DISCRIMINANT]])), "a batch that can't be read");
        assert!(!grants_authority_data(&[]));
    }

    #[test]
    fn test_token_instruction_wire_formats() {
        let source = Pubkey::new([1; 32]);
        let mint = Pubkey::new([2; 32]);
        let destination = Pubkey::new([3; 32]);
        let owner = Pubkey::new([4; 32]);

        let instruction = transfer(&source, &destination, &owner, 1_000);
        assert_eq!(instruction.program_id, token_program());
        assert_eq!(instruction.data, hex::decode("03e803000000000000").unwrap());

        let instruction = transfer_checked_with_program_id(&source, &mint, &destination, &owner, 1_000, 6, &token_2022_program());
        assert_eq!(instruction.program_id, token_2022_program());
        assert_eq!(instruction.data, hex::decode("0ce80300000000000006").unwrap());

        let instruction = sync_native(&source);
        assert_eq!(instruction.accounts, vec![AccountMeta::new_writable(source)]);
        assert_eq!(instruction.data, [17]);

        let instruction = close_account(&source, &destination, &owner);
        assert_eq!(instruction.accounts, vec![AccountMeta::new_writable(source), AccountMeta::new_writable(destination), AccountMeta::new_signer(owner)]);
        assert_eq!(instruction.data, [9]);
    }
}
