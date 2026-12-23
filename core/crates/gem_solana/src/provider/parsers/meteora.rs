use primitives::Transaction;

use crate::{
    METEORA_DAMM_V2_PROGRAM_ID, METEORA_DLMM_PROGRAM_ID, anchor,
    instructions::swap::{METEORA_DAMM_V2_SWAP, METEORA_DLMM_SWAP2},
    models::{BlockTransaction, Instruction},
};

use super::{ParseContext, ParseContextExt, SwapRequest, TransactionParser};

const METEORA_PROGRAMS: [&str; 2] = [METEORA_DAMM_V2_PROGRAM_ID, METEORA_DLMM_PROGRAM_ID];
const DAMM_V2_INPUT_TOKEN_ACCOUNT_INDEX: usize = 2;
const DAMM_V2_OUTPUT_TOKEN_ACCOUNT_INDEX: usize = 3;
const DLMM_INPUT_TOKEN_ACCOUNT_INDEX: usize = 4;
const DLMM_OUTPUT_TOKEN_ACCOUNT_INDEX: usize = 5;

pub(super) struct MeteoraParser;

impl TransactionParser<ParseContext<'_>, Transaction> for MeteoraParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.is_reverted_call(&METEORA_PROGRAMS)
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<Transaction> {
        context.make_swap_request_transaction(decode_swap_request)
    }
}

fn decode_swap_request<'a>(transaction: &'a BlockTransaction, program_id: &str, instruction: &Instruction, data: &[u8]) -> Option<SwapRequest<'a>> {
    match program_id {
        METEORA_DAMM_V2_PROGRAM_ID => SwapRequest::by_token_accounts(
            transaction,
            instruction,
            DAMM_V2_INPUT_TOKEN_ACCOUNT_INDEX,
            DAMM_V2_OUTPUT_TOKEN_ACCOUNT_INDEX,
            anchor::instruction_arguments(data, METEORA_DAMM_V2_SWAP)?,
        ),
        METEORA_DLMM_PROGRAM_ID => SwapRequest::by_token_accounts(
            transaction,
            instruction,
            DLMM_INPUT_TOKEN_ACCOUNT_INDEX,
            DLMM_OUTPUT_TOKEN_ACCOUNT_INDEX,
            anchor::instruction_arguments(data, METEORA_DLMM_SWAP2)?,
        ),
        _ => None,
    }
}
