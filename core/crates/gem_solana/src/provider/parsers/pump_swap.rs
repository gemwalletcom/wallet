use primitives::Transaction;

use crate::{
    PUMP_AMM_PROGRAM_ID, anchor,
    instructions::swap::{PUMP_AMM_BUY_EXACT_QUOTE_IN_V2, PUMP_AMM_SELL_V2},
    models::{BlockTransaction, Instruction},
};

use super::{ParseContext, ParseContextExt, SwapRequest, TransactionParser};

const BASE_MINT_INDEX: usize = 3;
const QUOTE_MINT_INDEX: usize = 4;

pub(super) struct PumpSwapParser;

impl TransactionParser<ParseContext<'_>, Transaction> for PumpSwapParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.is_reverted_call(&[PUMP_AMM_PROGRAM_ID])
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<Transaction> {
        context.make_swap_request_transaction(decode_swap_request)
    }
}

fn decode_swap_request<'a>(transaction: &'a BlockTransaction, program_id: &str, instruction: &Instruction, data: &[u8]) -> Option<SwapRequest<'a>> {
    if program_id != PUMP_AMM_PROGRAM_ID {
        return None;
    }
    if let Some(amounts) = anchor::instruction_arguments(data, PUMP_AMM_SELL_V2) {
        return SwapRequest::by_mints(transaction, instruction, BASE_MINT_INDEX, QUOTE_MINT_INDEX, amounts);
    }
    SwapRequest::by_mints(transaction, instruction, QUOTE_MINT_INDEX, BASE_MINT_INDEX, anchor::instruction_arguments(data, PUMP_AMM_BUY_EXACT_QUOTE_IN_V2)?)
}
