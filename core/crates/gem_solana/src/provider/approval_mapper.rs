use num_bigint::BigUint;
use primitives::{ApprovalData, Chain, SimulationResult, SimulationWarning};
use simulation::approval::ApprovalRequest;

use crate::{TokenApproval, models::TokenBalance, types::is_on_curve};

pub const UNVERIFIED_APPROVAL: &str = "Unable to verify a token approval";
const UNLIMITED_AMOUNT: u64 = 1 << 63;

pub fn map_token_approvals(result: SimulationResult, approvals: Vec<TokenApproval>, token_balances: &[TokenBalance], is_only_approval: bool) -> SimulationResult {
    approvals.into_iter().fold(result, |result, approval| {
        let Some(review) = review_approval(approval, token_balances) else {
            return result.prepend_warnings(vec![SimulationWarning::validation_error(UNVERIFIED_APPROVAL)]);
        };
        SimulationResult {
            header: if is_only_approval { review.header } else { result.header },
            payload: [result.payload, review.payload].concat(),
            ..result
        }
        .prepend_warnings(review.warnings)
    })
}

fn review_approval(approval: TokenApproval, token_balances: &[TokenBalance]) -> Option<SimulationResult> {
    let account_index = i64::from(approval.token_account_index);
    let account_mint = || token_balances.iter().find(|balance| balance.account_index == account_index).map(|balance| balance.mint.clone());
    let token = approval.mint.map(|mint| mint.to_base58()).or_else(account_mint)?;
    let spender = approval.spender?;
    let data = ApprovalData {
        token: token.clone(),
        spender: spender.to_base58(),
        value: BigUint::from(approval.amount),
        is_unlimited: approval.amount >= UNLIMITED_AMOUNT,
    };
    Some(ApprovalRequest::token_approval(Chain::Solana, token, data, None).review(is_on_curve(spender.as_bytes())))
}
