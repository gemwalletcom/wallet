use gem_encoding::borsh::{BorshDeserialize, DecodeError, Reader};
use primitives::Transaction;

use crate::{
    RAYDIUM_AMM_PROGRAM_ID, RAYDIUM_CLMM_PROGRAM_ID, RAYDIUM_CPMM_PROGRAM_ID, anchor,
    instructions::swap::{RAYDIUM_AMM_SWAP_BASE_IN_V2, RAYDIUM_CLMM_SWAP_ROUTER_BASE_IN, RAYDIUM_CLMM_SWAP_V2, RAYDIUM_CPMM_SWAP_BASE_INPUT, SwapAmounts},
    models::{BlockTransaction, Instruction},
};

use super::{ParseContext, ParseContextExt, SwapRequest, TransactionParser};

const RAYDIUM_PROGRAMS: [&str; 3] = [RAYDIUM_CLMM_PROGRAM_ID, RAYDIUM_CPMM_PROGRAM_ID, RAYDIUM_AMM_PROGRAM_ID];
const CLMM_SWAP_V2_INPUT_MINT_INDEX: usize = 11;
const CLMM_SWAP_V2_OUTPUT_MINT_INDEX: usize = 12;
const CLMM_ROUTER_PAYER_INDEX: usize = 0;
const CLMM_ROUTER_INPUT_MINT_INDEX: usize = 2;
const CLMM_ROUTER_FIRST_HOP_INDEX: usize = 6;
const CPMM_INPUT_MINT_INDEX: usize = 10;
const CPMM_OUTPUT_MINT_INDEX: usize = 11;
const AMM_INPUT_TOKEN_ACCOUNT_INDEX: usize = 5;
const AMM_OUTPUT_TOKEN_ACCOUNT_INDEX: usize = 6;

pub(super) struct RaydiumParser;

struct ClmmSwapV2Arguments {
    amounts: SwapAmounts,
    is_base_input: bool,
}

impl BorshDeserialize for ClmmSwapV2Arguments {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let amounts = reader.read()?;
        reader.skip(size_of::<u128>())?;
        Ok(Self { amounts, is_base_input: reader.read()? })
    }
}

impl TransactionParser<ParseContext<'_>, Transaction> for RaydiumParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.is_reverted_call(&RAYDIUM_PROGRAMS)
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<Transaction> {
        context.make_swap_request_transaction(decode_swap_request)
    }
}

fn decode_swap_request<'a>(transaction: &'a BlockTransaction, program_id: &str, instruction: &Instruction, data: &[u8]) -> Option<SwapRequest<'a>> {
    match program_id {
        RAYDIUM_CLMM_PROGRAM_ID => decode_clmm_swap_request(transaction, instruction, data),
        RAYDIUM_CPMM_PROGRAM_ID => SwapRequest::by_mints(transaction, instruction, CPMM_INPUT_MINT_INDEX, CPMM_OUTPUT_MINT_INDEX, anchor::instruction_arguments(data, RAYDIUM_CPMM_SWAP_BASE_INPUT)?),
        RAYDIUM_AMM_PROGRAM_ID => {
            let amounts = SwapAmounts::deserialize(&mut data.strip_prefix(&[RAYDIUM_AMM_SWAP_BASE_IN_V2])?).ok()?;
            SwapRequest::by_token_accounts(transaction, instruction, AMM_INPUT_TOKEN_ACCOUNT_INDEX, AMM_OUTPUT_TOKEN_ACCOUNT_INDEX, amounts)
        }
        _ => None,
    }
}

fn decode_clmm_swap_request<'a>(transaction: &'a BlockTransaction, instruction: &Instruction, data: &[u8]) -> Option<SwapRequest<'a>> {
    if let Some(ClmmSwapV2Arguments { amounts, is_base_input }) = anchor::instruction_arguments(data, RAYDIUM_CLMM_SWAP_V2) {
        return SwapRequest::by_mints(transaction, instruction, CLMM_SWAP_V2_INPUT_MINT_INDEX, CLMM_SWAP_V2_OUTPUT_MINT_INDEX, is_base_input.then_some(amounts)?);
    }
    let amounts = anchor::instruction_arguments(data, RAYDIUM_CLMM_SWAP_ROUTER_BASE_IN)?;
    let payer = transaction.instruction_account(instruction, CLMM_ROUTER_PAYER_INDEX)?;
    let to_mint = (CLMM_ROUTER_FIRST_HOP_INDEX..instruction.accounts.len())
        .rev()
        .filter_map(|position| transaction.instruction_token_account(instruction, position))
        .find(|account| account.owner == payer)?
        .mint;
    Some(SwapRequest {
        from_mint: transaction.instruction_account(instruction, CLMM_ROUTER_INPUT_MINT_INDEX)?,
        to_mint,
        amounts,
    })
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;
    use primitives::testkit::json::load_json_rpc_result;
    use primitives::{AssetId, Chain, SwapProvider, TransactionState, TransactionSwapMetadata, TransactionType};

    use crate::{USDT_TOKEN_MINT, provider::testkit::map_reverted_transaction};

    #[test]
    fn test_parse_reverted_clmm_swap_v2() {
        let transaction = map_reverted_transaction(load_json_rpc_result(include_str!("../../../testdata/swap_raydium_native_referral_fee.json"))).unwrap();

        assert_eq!((transaction.transaction_type.clone(), transaction.state), (TransactionType::Swap, TransactionState::Reverted));
        assert_eq!(
            transaction.swap_metadata(),
            Some(TransactionSwapMetadata::new(
                AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                BigUint::from(1_000_000u64),
                Chain::Solana.as_asset_id(),
                BigUint::from(9_292_804u64),
                SwapProvider::RaydiumClmm,
            ))
        );
    }
}
