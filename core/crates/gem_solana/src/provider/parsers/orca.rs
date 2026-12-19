use gem_encoding::borsh::{BorshDeserialize, DecodeError, Reader};
use primitives::Transaction;

use crate::{
    ORCA_WHIRLPOOL_PROGRAM_ID, anchor,
    instructions::swap::{ORCA_SWAP_V2, ORCA_TWO_HOP_SWAP_V2, SwapAmounts},
    models::{BlockTransaction, Instruction},
};

use super::{ParseContext, ParseContextExt, SwapRequest, TransactionParser};

const SWAP_V2_MINT_A_INDEX: usize = 5;
const SWAP_V2_MINT_B_INDEX: usize = 6;
const TWO_HOP_SWAP_V2_INPUT_MINT_INDEX: usize = 2;
const TWO_HOP_SWAP_V2_OUTPUT_MINT_INDEX: usize = 4;

pub(super) struct OrcaParser;

struct SwapV2Arguments {
    amounts: SwapAmounts,
    amount_specified_is_input: bool,
    a_to_b: bool,
}

impl BorshDeserialize for SwapV2Arguments {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        let amounts = reader.read()?;
        reader.skip(size_of::<u128>())?;
        Ok(Self {
            amounts,
            amount_specified_is_input: reader.read()?,
            a_to_b: reader.read()?,
        })
    }
}

struct TwoHopSwapV2Arguments {
    amounts: SwapAmounts,
    amount_specified_is_input: bool,
}

impl BorshDeserialize for TwoHopSwapV2Arguments {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            amounts: reader.read()?,
            amount_specified_is_input: reader.read()?,
        })
    }
}

impl TransactionParser<ParseContext<'_>, Transaction> for OrcaParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.is_reverted_call(&[ORCA_WHIRLPOOL_PROGRAM_ID])
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<Transaction> {
        context.make_swap_request_transaction(decode_swap_request)
    }
}

fn decode_swap_request<'a>(transaction: &'a BlockTransaction, program_id: &str, instruction: &Instruction, data: &[u8]) -> Option<SwapRequest<'a>> {
    if program_id != ORCA_WHIRLPOOL_PROGRAM_ID {
        return None;
    }
    if let Some(SwapV2Arguments { amounts, amount_specified_is_input, a_to_b }) = anchor::instruction_arguments(data, ORCA_SWAP_V2) {
        let (from, to) = if a_to_b { (SWAP_V2_MINT_A_INDEX, SWAP_V2_MINT_B_INDEX) } else { (SWAP_V2_MINT_B_INDEX, SWAP_V2_MINT_A_INDEX) };
        return SwapRequest::by_mints(transaction, instruction, from, to, amount_specified_is_input.then_some(amounts)?);
    }
    let TwoHopSwapV2Arguments { amounts, amount_specified_is_input } = anchor::instruction_arguments(data, ORCA_TWO_HOP_SWAP_V2)?;
    SwapRequest::by_mints(transaction, instruction, TWO_HOP_SWAP_V2_INPUT_MINT_INDEX, TWO_HOP_SWAP_V2_OUTPUT_MINT_INDEX, amount_specified_is_input.then_some(amounts)?)
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;
    use primitives::testkit::json::load_json_rpc_result;
    use primitives::{AssetId, Chain, SwapProvider, TransactionState, TransactionSwapMetadata, TransactionType, asset_constants::SOLANA_USDC_ASSET_ID};

    use super::*;
    use crate::{USDT_TOKEN_MINT, models::SingleTransaction, provider::testkit::map_reverted_transaction};
    use gem_encoding::{decode_base58, encode_base58};

    #[test]
    fn test_parse_reverted_swap_v2() {
        let b_to_a = map_reverted_transaction(load_json_rpc_result(include_str!("../../../testdata/swap_orca_referral_fee.json"))).unwrap();
        let a_to_b = map_reverted_transaction(load_json_rpc_result(include_str!("../../../testdata/swap_orca_native_input_referral_fee.json"))).unwrap();

        assert_eq!((b_to_a.transaction_type.clone(), b_to_a.state), (TransactionType::Swap, TransactionState::Reverted));
        assert_eq!(
            b_to_a.swap_metadata(),
            Some(TransactionSwapMetadata::new(
                AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                BigUint::from(1_194_000u64),
                AssetId::from_token(Chain::Solana, "mSoLzYCxHdYgdzU16g5QSh3i5K3z3KZK7ytfqcJm7So"),
                BigUint::from(9_883_563u64),
                SwapProvider::Orca,
            ))
        );
        assert_eq!(
            a_to_b.swap_metadata(),
            Some(TransactionSwapMetadata::new(
                Chain::Solana.as_asset_id(),
                BigUint::from(9_950_000u64),
                SOLANA_USDC_ASSET_ID.clone(),
                BigUint::from(1_021_872u64),
                SwapProvider::Orca,
            ))
        );
    }

    #[test]
    fn test_parse_reverted_exact_out_swap_v2() {
        let mut transaction: SingleTransaction = load_json_rpc_result(include_str!("../../../testdata/swap_orca_referral_fee.json"));
        let message = &mut transaction.transaction.message;
        let orca = message.account_keys.iter().position(|key| key == ORCA_WHIRLPOOL_PROGRAM_ID).unwrap();
        let swap = message.instructions.iter_mut().find(|instruction| instruction.program_id_index == orca).unwrap();
        let mut data = decode_base58(&swap.data).unwrap();
        data[anchor::global_discriminator(ORCA_SWAP_V2).len() + 2 * size_of::<u64>() + size_of::<u128>()] = 0;
        swap.data = encode_base58(&data);

        assert_eq!(map_reverted_transaction(transaction).unwrap().transaction_type, TransactionType::SmartContractCall);
    }
}
