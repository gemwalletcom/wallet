use num_bigint::{BigInt, BigUint};
use primitives::{ApprovalData, Chain, SimulationResult};
use simulation::{AuthorityChanges, approval::ApprovalRequest};

use crate::{Pubkey, models::ControlledAccount};

const UNLIMITED_DELEGATED_AMOUNT: u64 = 1 << 63;

pub fn map_authority_changes(wallet: &Pubkey, before: &[Option<ControlledAccount>], after: &[Option<ControlledAccount>]) -> AuthorityChanges {
    let closer = |account: &Option<ControlledAccount>| account.as_ref().and_then(ControlledAccount::coin_closer);
    AuthorityChanges {
        approvals: before.iter().zip(after).filter_map(|(before, after)| granted_approval(wallet, *before, (*after)?)).collect(),
        changes_control: before.iter().zip(after).any(|(before, after)| closer(after).is_some_and(|address| address != *wallet) && closer(after) != closer(before)),
        held_coin_change: stake_lamports(after) - stake_lamports(before),
    }
}

fn granted_approval(wallet: &Pubkey, before: Option<ControlledAccount>, after: ControlledAccount) -> Option<SimulationResult> {
    let ControlledAccount::Token { mint, delegate: Some(delegate), .. } = after else {
        return None;
    };
    let had = match before {
        Some(ControlledAccount::Token { delegate: Some(before), .. }) if before.address == delegate.address => before.amount,
        Some(_) | None => 0,
    };
    if delegate.address == *wallet || delegate.amount <= had {
        return None;
    }
    let approval = ApprovalData {
        token: mint.to_base58(),
        spender: delegate.address.to_base58(),
        value: BigUint::from(delegate.amount),
        is_unlimited: delegate.amount >= UNLIMITED_DELEGATED_AMOUNT,
    };
    Some(ApprovalRequest::token_approval(Chain::Solana, mint.to_base58(), approval, None).review(delegate.address.is_on_curve()))
}

fn stake_lamports(accounts: &[Option<ControlledAccount>]) -> BigInt {
    accounts.iter().flatten().map(|account| BigInt::from(account.stake_lamports())).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{find_program_address, instructions::program_ids::token_program, models::TokenDelegate, testkit::test_wallet_pubkey};

    fn changes(before: Option<ControlledAccount>, after: Option<ControlledAccount>) -> AuthorityChanges {
        map_authority_changes(&test_wallet_pubkey(), &[before], &[after])
    }

    #[test]
    fn test_map_authority_changes_finds_an_approval_left_on_a_token_account() {
        let mint = Pubkey::mock(7);
        let (program, _) = find_program_address(&token_program(), &[b"delegate"]).unwrap();
        let wallet = Pubkey::from_base58(primitives::testkit::signer_mock::TEST_SOLANA_SENDER).unwrap();
        let token = |delegate: Option<TokenDelegate>| Some(ControlledAccount::Token { mint, delegate, coin_closer: None });
        let delegated = |address: Pubkey, amount: u64| token(Some(TokenDelegate { address, amount }));
        let approval = |spender: Pubkey, amount: u64, is_unlimited: bool| {
            let approval = ApprovalData {
                token: mint.to_base58(),
                spender: spender.to_base58(),
                value: BigUint::from(amount),
                is_unlimited,
            };
            vec![ApprovalRequest::token_approval(Chain::Solana, mint.to_base58(), approval, None).review(spender == wallet)]
        };

        for (before, after, expected) in [
            (token(None), delegated(program, 100), approval(program, 100, false)),
            (None, delegated(program, 100), approval(program, 100, false)),
            (delegated(program, 40), delegated(program, 100), approval(program, 100, false)),
            (token(None), delegated(program, u64::MAX - 1), approval(program, u64::MAX - 1, true)),
            (token(None), delegated(wallet, 100), approval(wallet, 100, false)),
            (token(None), token(None), vec![]),
            (delegated(program, 100), delegated(program, 100), vec![]),
            (delegated(program, 100), delegated(program, 40), vec![]),
            (delegated(program, 100), token(None), vec![]),
            (token(None), delegated(program, 0), vec![]),
            (token(None), None, vec![]),
        ] {
            assert_eq!(
                changes(before, after),
                AuthorityChanges {
                    approvals: expected,
                    ..AuthorityChanges::default()
                }
            );
        }
    }

    #[test]
    fn test_map_authority_changes_finds_another_address_that_can_close_wrapped_coins() {
        let (wallet, stranger) = (test_wallet_pubkey(), Pubkey::mock(9));
        let wrapped = |coin_closer: Option<Pubkey>| {
            Some(ControlledAccount::Token {
                mint: Pubkey::mock(7),
                delegate: None,
                coin_closer,
            })
        };
        for (before, after, expected) in [
            (wrapped(None), wrapped(Some(stranger)), true),
            (None, wrapped(Some(stranger)), true),
            (wrapped(Some(stranger)), wrapped(Some(stranger)), false),
            (wrapped(Some(stranger)), wrapped(None), false),
            (wrapped(None), wrapped(Some(wallet)), false),
        ] {
            assert_eq!(changes(before, after).changes_control, expected);
        }
    }

    #[test]
    fn test_map_authority_changes_counts_stake_the_wallet_controls() {
        let stake = |lamports: u64| Some(ControlledAccount::Stake { lamports });
        let change = |before: &[Option<ControlledAccount>], after: &[Option<ControlledAccount>]| map_authority_changes(&test_wallet_pubkey(), before, after).held_coin_change;

        assert_eq!(change(&[stake(900)], &[None]), BigInt::from(-900), "taken over, withdrawn or merged away");
        assert_eq!(change(&[stake(900), None], &[stake(600), stake(300)]), BigInt::ZERO, "split and kept");
        assert_eq!(change(&[stake(900), None], &[stake(600), None]), BigInt::from(-300), "split away");
        assert_eq!(change(&[None], &[stake(900)]), BigInt::from(900), "newly staked");
    }
}
