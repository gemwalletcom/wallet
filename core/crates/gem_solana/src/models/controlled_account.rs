use gem_encoding::borsh::{BorshDeserialize, DecodeError, Reader};

use crate::{Pubkey, SolanaDataSlice, models::AccountData};
use primitives::contract_constants::{SOLANA_STAKE_PROGRAM_ID, SOLANA_TOKEN_2022_PROGRAM_ID, SOLANA_TOKEN_PROGRAM_ID};

const STAKE_WITHDRAWER_OFFSET: usize = 44;
const TOKEN_ACCOUNT_LENGTH: usize = 165;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TokenDelegate {
    pub address: Pubkey,
    pub amount: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ControlledAccount {
    Token { mint: Pubkey, delegate: Option<TokenDelegate>, coin_closer: Option<Pubkey> },
    Stake { lamports: u64 },
}

impl ControlledAccount {
    pub const CONTROL_SLICE: SolanaDataSlice = SolanaDataSlice { offset: 0, length: TOKEN_ACCOUNT_LENGTH };

    pub fn decode(account: &AccountData, wallet: &Pubkey) -> Option<Self> {
        let data = account.decoded_data().ok()?;
        match account.owner.as_str() {
            SOLANA_TOKEN_PROGRAM_ID | SOLANA_TOKEN_2022_PROGRAM_ID => {
                let token = TokenAccountControl::deserialize(&mut &data[..]).ok()?;
                (token.owner == *wallet).then_some(Self::Token {
                    mint: token.mint,
                    delegate: token.delegate,
                    coin_closer: token.coin_closer,
                })
            }
            SOLANA_STAKE_PROGRAM_ID => {
                let withdrawer = Pubkey::deserialize(&mut data.get(STAKE_WITHDRAWER_OFFSET..)?).ok()?;
                (withdrawer == *wallet).then_some(Self::Stake { lamports: account.lamports })
            }
            _ => None,
        }
    }

    pub fn coin_closer(&self) -> Option<Pubkey> {
        match self {
            Self::Token { coin_closer, .. } => *coin_closer,
            Self::Stake { .. } => None,
        }
    }

    pub fn stake_lamports(&self) -> u64 {
        match self {
            Self::Stake { lamports } => *lamports,
            Self::Token { .. } => 0,
        }
    }
}

struct TokenAccountControl {
    mint: Pubkey,
    owner: Pubkey,
    delegate: Option<TokenDelegate>,
    coin_closer: Option<Pubkey>,
}

impl BorshDeserialize for TokenAccountControl {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let mint = reader.read()?;
        let owner = reader.read()?;
        let has_delegate = reader.skip(size_of::<u64>())?.read::<u32>()? != 0;
        let address = reader.read()?;
        let holds_coin = reader.skip(size_of::<u8>())?.read::<u32>()? != 0;
        let amount = reader.skip(size_of::<u64>())?.read()?;
        let has_closer = reader.read::<u32>()? != 0;
        let closer = reader.read()?;
        Ok(Self {
            mint,
            owner,
            delegate: has_delegate.then_some(TokenDelegate { address, amount }),
            coin_closer: (holds_coin && has_closer).then_some(closer),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decode() {
        let (mint, wallet, stranger) = (Pubkey::mock(7), Pubkey::mock(8), Pubkey::mock(9));
        let delegate = Some(TokenDelegate { address: stranger, amount: 100 });
        let token = AccountData::mock_token_account(&mint, &wallet, delegate, None);
        let stake = AccountData::mock_stake_account(&wallet, 900);

        assert_eq!(ControlledAccount::decode(&token, &wallet), Some(ControlledAccount::Token { mint, delegate, coin_closer: None }));
        assert_eq!(
            ControlledAccount::decode(&AccountData::mock_token_account(&mint, &wallet, None, Some(stranger)), &wallet),
            Some(ControlledAccount::Token {
                mint,
                delegate: None,
                coin_closer: Some(stranger),
            })
        );
        assert_eq!(ControlledAccount::decode(&stake, &wallet), Some(ControlledAccount::Stake { lamports: 900 }));
        for account in [&token, &stake, &AccountData::mock()] {
            assert_eq!(ControlledAccount::decode(account, &stranger), None);
        }
    }
}
