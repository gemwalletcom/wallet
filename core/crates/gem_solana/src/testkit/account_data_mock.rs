use gem_encoding::encode_base64;

use crate::{
    Pubkey, STAKE_PROGRAM_ID, SYSTEM_PROGRAM_ID, TOKEN_PROGRAM,
    models::{AccountData, TokenDelegate, ValueData},
};

impl AccountData {
    pub(crate) fn mock() -> Self {
        ValueData {
            data: vec![],
            owner: SYSTEM_PROGRAM_ID.to_string(),
            lamports: 0,
        }
    }

    pub(crate) fn mock_token_account(mint: &Pubkey, owner: &Pubkey, delegate: Option<TokenDelegate>, coin_closer: Option<Pubkey>) -> Self {
        let (tag, address, delegated_amount) = delegate.map_or((0u32, Pubkey::mock(0), 0u64), |delegate| (1, delegate.address, delegate.amount));
        let (closer_tag, closer) = coin_closer.map_or((0u32, Pubkey::mock(0)), |closer| (1, closer));
        let data = [
            mint.as_bytes().as_slice(),
            owner.as_bytes(),
            &[0; 8],
            &tag.to_le_bytes(),
            address.as_bytes(),
            &[1],
            &closer_tag.to_le_bytes(),
            &[0; 8],
            &delegated_amount.to_le_bytes(),
            &closer_tag.to_le_bytes(),
            closer.as_bytes(),
        ]
        .concat();
        Self {
            data: vec![encode_base64(&data), "base64".to_string()],
            owner: TOKEN_PROGRAM.to_string(),
            ..Self::mock()
        }
    }

    pub(crate) fn mock_stake_account(withdrawer: &Pubkey, lamports: u64) -> Self {
        let data = [2u32.to_le_bytes().as_slice(), &[0; 8], withdrawer.as_bytes(), withdrawer.as_bytes()].concat();
        Self {
            data: vec![encode_base64(&data), "base64".to_string()],
            owner: STAKE_PROGRAM_ID.to_string(),
            lamports,
        }
    }
}
