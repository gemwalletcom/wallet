use num_bigint::BigInt;
use primitives::{Asset, Chain, SimulationBalanceChange, SimulationResult, SimulationWarning};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AuthorityChanges {
    pub approvals: Vec<SimulationResult>,
    pub changes_control: bool,
    pub held_coin_change: BigInt,
}

impl AuthorityChanges {
    pub fn apply_to(self, result: SimulationResult, chain: Chain, fee: BigInt) -> SimulationResult {
        let coin = Asset::from_chain(chain);
        let wallet_change: BigInt = result.balance_changes.iter().filter(|change| change.asset_id == coin.id).map(|change| &change.value).sum();
        let coin_change = wallet_change + &self.held_coin_change;
        let sends_coin = coin_change < -fee;
        let sends_token = result.balance_changes.iter().any(|change| change.asset_id != coin.id && change.value < BigInt::ZERO);
        let header = match (self.approvals.as_slice(), result.header) {
            ([], header) => header,
            ([approval], None) if !sends_coin && !sends_token => approval.header.clone(),
            _ => None,
        };
        let balance_changes = match sends_coin && self.held_coin_change < BigInt::ZERO {
            true => {
                let others = result.balance_changes.into_iter().filter(|change| change.asset_id != coin.id);
                std::iter::once(SimulationBalanceChange::new(coin.id.clone(), coin_change).with_asset(coin.clone())).chain(others).collect()
            }
            false => result.balance_changes,
        };
        let control_warning = self.changes_control.then(SimulationWarning::account_control_change).into_iter().collect();

        self.approvals
            .into_iter()
            .fold(SimulationResult { header, balance_changes, ..result }, |result, approval| {
                let payload = [result.payload, approval.payload].concat();
                SimulationResult { payload, ..result }.prepend_warnings(approval.warnings)
            })
            .prepend_warnings(control_warning)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::BigUint;
    use primitives::{ApprovalData, AssetId, SimulationHeader, SimulationPayloadFieldKind};

    use crate::approval::ApprovalRequest;

    const FEE: i64 = 5_000;

    fn approval() -> SimulationResult {
        let approval = ApprovalData {
            token: "token".to_string(),
            spender: "spender".to_string(),
            value: BigUint::from(100u32),
            is_unlimited: false,
        };
        ApprovalRequest::token_approval(Chain::Solana, "token".to_string(), approval, None).review(false)
    }

    fn wallet_change(value: i64) -> SimulationResult {
        SimulationResult {
            balance_changes: vec![SimulationBalanceChange::new(AssetId::from_chain(Chain::Solana), BigInt::from(value))],
            ..SimulationResult::default()
        }
    }

    fn apply(changes: AuthorityChanges, result: SimulationResult) -> SimulationResult {
        changes.apply_to(result, Chain::Solana, BigInt::from(FEE))
    }

    #[test]
    fn test_apply_to_heads_with_an_approval_only_when_nothing_else_is_sent() {
        let approvals = |count: usize| AuthorityChanges {
            approvals: vec![approval(); count],
            ..AuthorityChanges::default()
        };
        let transfer = SimulationResult {
            header: Some(SimulationHeader {
                asset_id: AssetId::from_token(Chain::Solana, "other"),
                value: Some(BigUint::from(1u32)),
                is_unlimited: false,
            }),
            ..wallet_change(-FEE)
        };

        let token_change = |id: &str| SimulationBalanceChange::new(AssetId::from_token(Chain::Solana, id), BigInt::from(-1));
        let two_tokens = SimulationResult {
            balance_changes: vec![token_change("first"), token_change("second")],
            ..SimulationResult::default()
        };

        assert_eq!(apply(approvals(1), wallet_change(-FEE)).header, approval().header);
        for (changes, result) in [(approvals(1), transfer.clone()), (approvals(1), two_tokens), (approvals(1), wallet_change(-FEE - 1)), (approvals(2), wallet_change(-FEE))] {
            let count = changes.approvals.len();
            let applied = apply(changes, result);
            assert_eq!(applied.header, None);
            assert_eq!(applied.payload.iter().filter(|field| field.kind == SimulationPayloadFieldKind::Value).count(), count);
        }
        assert_eq!(apply(AuthorityChanges::default(), transfer.clone()), transfer);
    }

    #[test]
    fn test_apply_to_counts_held_coins_that_leave() {
        for (held_coin_change, wallet, expected) in [(-900_000, -FEE, -905_000), (-900_000, 395_000, -505_000), (-900_000, 895_000, 895_000), (900_000, -905_000, -905_000), (0, -FEE, -FEE)] {
            let changes = AuthorityChanges {
                held_coin_change: BigInt::from(held_coin_change),
                ..AuthorityChanges::default()
            };
            let values: Vec<BigInt> = apply(changes, wallet_change(wallet)).balance_changes.into_iter().map(|change| change.value).collect();
            assert_eq!(values, vec![BigInt::from(expected)]);
        }
    }

    #[test]
    fn test_apply_to_stops_a_control_change() {
        let changes = |changes_control: bool| AuthorityChanges {
            approvals: vec![approval()],
            changes_control,
            ..AuthorityChanges::default()
        };
        assert!(apply(changes(true), wallet_change(-FEE)).has_critical_warning());
        assert!(!apply(changes(false), wallet_change(-FEE)).has_critical_warning());
    }
}
