use gem_encoding::borsh::{BorshDeserialize, DecodeError, Reader};
use primitives::Transaction;

use crate::{
    OKX_DEX_V2_PROGRAM_ID, anchor,
    instructions::swap::SwapAmounts,
    models::{BlockTransaction, Instruction},
};

use super::{ParseContext, ParseContextExt, SwapRequest, TransactionParser, quoted_minimum_out};

const SWAPS: [&str; 11] = [
    "swap",
    "proxy_swap",
    "swap_tob",
    "swap_tob_enhanced",
    "swap_tob_v2",
    "swap_tob_v3",
    "swap_tob_with_receiver",
    "swap_tob_with_receiver_v3",
    "swap_toc",
    "swap_toc_v2",
    "swap_toc_v3",
];
const SOURCE_MINT_INDEX: usize = 3;
const DESTINATION_MINT_INDEX: usize = 4;

pub(super) struct OkxParser;

struct SwapArguments {
    amount_in: u64,
    expect_amount_out: u64,
    slippage_bps: u16,
}

impl BorshDeserialize for SwapArguments {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        reader.skip(size_of::<u64>())?;
        Ok(Self {
            amount_in: reader.read()?,
            expect_amount_out: reader.read()?,
            slippage_bps: reader.read()?,
        })
    }
}

impl From<SwapArguments> for SwapAmounts {
    fn from(arguments: SwapArguments) -> Self {
        Self {
            amount_in: arguments.amount_in,
            minimum_out: quoted_minimum_out(arguments.expect_amount_out, arguments.slippage_bps),
        }
    }
}

impl TransactionParser<ParseContext<'_>, Transaction> for OkxParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.is_reverted_call(&[OKX_DEX_V2_PROGRAM_ID])
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<Transaction> {
        context.make_swap_request_transaction(decode_swap_request)
    }
}

fn decode_swap_request<'a>(transaction: &'a BlockTransaction, program_id: &str, instruction: &Instruction, data: &[u8]) -> Option<SwapRequest<'a>> {
    if program_id != OKX_DEX_V2_PROGRAM_ID {
        return None;
    }
    let arguments = SWAPS.into_iter().find_map(|name| anchor::instruction_arguments::<SwapArguments>(data, name))?;
    SwapRequest::by_mints(transaction, instruction, SOURCE_MINT_INDEX, DESTINATION_MINT_INDEX, arguments.into())
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;
    use primitives::testkit::json::load_json_rpc_result;
    use primitives::{AssetId, Chain, SwapProvider, TransactionState, TransactionSwapMetadata, TransactionType, asset_constants::SOLANA_USDC_ASSET_ID};

    use crate::{OKX_DEX_V2_PROGRAM_ID, provider::testkit::map_reverted_transaction};

    #[test]
    fn test_parse_reverted_swap_tob() {
        let transaction = map_reverted_transaction(load_json_rpc_result(include_str!("../../../testdata/swap_okx_token_to_token.json"))).unwrap();

        assert_eq!((transaction.transaction_type.clone(), transaction.state), (TransactionType::Swap, TransactionState::Reverted));
        assert_eq!(transaction.contract.as_deref(), Some(OKX_DEX_V2_PROGRAM_ID));
        assert_eq!(transaction.value, BigUint::from(55_780_969u64));
        assert_eq!(
            transaction.swap_metadata(),
            Some(TransactionSwapMetadata::new(
                SOLANA_USDC_ASSET_ID.clone(),
                BigUint::from(55_780_969u64),
                AssetId::from_token(Chain::Solana, "HmMubgKx91Tpq3jmfcKQwsv5HrErqnCTTRJMB6afFR2u"),
                BigUint::from(2_168_249_856_498u64),
                SwapProvider::Okx,
            ))
        );
    }
}
