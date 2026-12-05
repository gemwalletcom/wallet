use primitives::TransactionFailureReason;

use crate::models::{BlockTransaction, InstructionError, TransactionError};
use crate::{ASSOCIATED_TOKEN_ACCOUNT_PROGRAM, JUPITER_PROGRAM_ID, OKX_DEX_V2_PROGRAM_ID, PUMP_AMM_PROGRAM_ID, SYSTEM_PROGRAM_ID};

const SYSTEM_INSUFFICIENT_LAMPORTS: u32 = 1;
const JUPITER_SLIPPAGE_TOLERANCE_EXCEEDED: u32 = 6001;
const OKX_MIN_RETURN_NOT_REACHED: u32 = 6010;
const PUMP_AMM_EXCEEDED_SLIPPAGE: u32 = 6004;
const PUMP_AMM_BUY_SLIPPAGE_BELOW_MIN_BASE_AMOUNT_OUT: u32 = 6040;

pub fn map_failure_reason(transaction: &BlockTransaction) -> Option<TransactionFailureReason> {
    match transaction.meta.err.as_ref()? {
        TransactionError::InsufficientFundsForRent { .. } => Some(TransactionFailureReason::InsufficientFee),
        TransactionError::InstructionError(_, InstructionError::ComputationalBudgetExceeded) => Some(TransactionFailureReason::OutOfGas),
        TransactionError::InstructionError(index, InstructionError::Custom(code)) => {
            let instruction = transaction.transaction.message.instructions.get(*index)?;
            map_program_error(transaction.instruction_program(instruction)?, *code)
        }
        TransactionError::InstructionError(_, InstructionError::Other(_)) | TransactionError::Other(_) => None,
    }
}

fn map_program_error(program: &str, code: u32) -> Option<TransactionFailureReason> {
    match (program, code) {
        (SYSTEM_PROGRAM_ID | ASSOCIATED_TOKEN_ACCOUNT_PROGRAM, SYSTEM_INSUFFICIENT_LAMPORTS) => Some(TransactionFailureReason::InsufficientFee),
        (JUPITER_PROGRAM_ID, JUPITER_SLIPPAGE_TOLERANCE_EXCEEDED) | (OKX_DEX_V2_PROGRAM_ID, OKX_MIN_RETURN_NOT_REACHED) | (PUMP_AMM_PROGRAM_ID, PUMP_AMM_EXCEEDED_SLIPPAGE | PUMP_AMM_BUY_SLIPPAGE_BELOW_MIN_BASE_AMOUNT_OUT) => {
            Some(TransactionFailureReason::PriceChanged)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_map_failure_reason() {
        let transactions: HashMap<String, BlockTransaction> = serde_json::from_str(include_str!("../../testdata/transaction_failure_reasons.json")).unwrap();
        let reason = |name: &str| map_failure_reason(&transactions[name]);

        assert_eq!(reason("insufficient_lamports"), Some(TransactionFailureReason::InsufficientFee));
        assert_eq!(reason("insufficient_lamports_direct"), Some(TransactionFailureReason::InsufficientFee));
        assert_eq!(reason("insufficient_funds_for_rent"), Some(TransactionFailureReason::InsufficientFee));
        assert_eq!(reason("compute_budget_exceeded"), Some(TransactionFailureReason::OutOfGas));
        assert_eq!(reason("jupiter_slippage"), Some(TransactionFailureReason::PriceChanged));
        assert_eq!(reason("okx_min_return"), Some(TransactionFailureReason::PriceChanged));
        assert_eq!(reason("pump_amm_buy_slippage"), Some(TransactionFailureReason::PriceChanged));
        assert_eq!(reason("pump_amm_exceeded_slippage"), Some(TransactionFailureReason::PriceChanged));
        assert_eq!(reason("raydium_clmm_tick_array"), None);
    }
}
