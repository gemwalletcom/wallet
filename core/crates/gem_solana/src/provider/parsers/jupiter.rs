use gem_encoding::borsh::{BorshDeserialize, DecodeError, Reader};
use primitives::Transaction;

use crate::{
    JUPITER_PROGRAM_ID, anchor,
    instructions::swap::{JUPITER_ROUTE_V2, JUPITER_SHARED_ACCOUNTS_ROUTE_V2, SwapAmounts},
    models::{BlockTransaction, Instruction},
};

use super::{ParseContext, ParseContextExt, SwapRequest, TransactionParser, quoted_minimum_out};

const ROUTE_V2_SOURCE_MINT_INDEX: usize = 3;
const ROUTE_V2_DESTINATION_MINT_INDEX: usize = 4;
const SHARED_ACCOUNTS_ROUTE_V2_SOURCE_MINT_INDEX: usize = 6;
const SHARED_ACCOUNTS_ROUTE_V2_DESTINATION_MINT_INDEX: usize = 7;

pub(super) struct JupiterParser;

struct RouteV2Arguments {
    in_amount: u64,
    quoted_out_amount: u64,
    slippage_bps: u16,
}

impl BorshDeserialize for RouteV2Arguments {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        Ok(Self {
            in_amount: reader.read()?,
            quoted_out_amount: reader.read()?,
            slippage_bps: reader.read()?,
        })
    }
}

impl From<RouteV2Arguments> for SwapAmounts {
    fn from(arguments: RouteV2Arguments) -> Self {
        Self {
            amount_in: arguments.in_amount,
            minimum_out: quoted_minimum_out(arguments.quoted_out_amount, arguments.slippage_bps),
        }
    }
}

struct SharedAccountsRouteV2Arguments {
    route: RouteV2Arguments,
}

impl BorshDeserialize for SharedAccountsRouteV2Arguments {
    fn deserialize_reader(reader: &mut Reader<'_>) -> Result<Self, DecodeError> {
        reader.skip(size_of::<u8>())?;
        Ok(Self { route: reader.read()? })
    }
}

impl TransactionParser<ParseContext<'_>, Transaction> for JupiterParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.is_reverted_call(&[JUPITER_PROGRAM_ID])
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<Transaction> {
        context.make_swap_request_transaction(decode_swap_request)
    }
}

fn decode_swap_request<'a>(transaction: &'a BlockTransaction, program_id: &str, instruction: &Instruction, data: &[u8]) -> Option<SwapRequest<'a>> {
    if program_id != JUPITER_PROGRAM_ID {
        return None;
    }
    if let Some(arguments) = anchor::instruction_arguments::<RouteV2Arguments>(data, JUPITER_ROUTE_V2) {
        return SwapRequest::by_mints(transaction, instruction, ROUTE_V2_SOURCE_MINT_INDEX, ROUTE_V2_DESTINATION_MINT_INDEX, arguments.into());
    }
    let arguments = anchor::instruction_arguments::<SharedAccountsRouteV2Arguments>(data, JUPITER_SHARED_ACCOUNTS_ROUTE_V2)?;
    SwapRequest::by_mints(transaction, instruction, SHARED_ACCOUNTS_ROUTE_V2_SOURCE_MINT_INDEX, SHARED_ACCOUNTS_ROUTE_V2_DESTINATION_MINT_INDEX, arguments.route.into())
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;
    use primitives::testkit::json::load_json_rpc_result;
    use primitives::{AssetId, Chain, SwapProvider, TransactionState, TransactionSwapMetadata, TransactionType, asset_constants::SOLANA_USDC_ASSET_ID};

    use crate::{JUPITER_PROGRAM_ID, MAYAN_CPI_PROXY_PROGRAM_ID, USDT_TOKEN_MINT, models::SingleTransaction, provider::testkit::map_reverted_transaction};

    #[test]
    fn test_parse_reverted_route_v2() {
        let transaction = map_reverted_transaction(load_json_rpc_result(include_str!("../../../testdata/swap_jupiter_referral_fee.json"))).unwrap();

        assert_eq!((transaction.transaction_type.clone(), transaction.state), (TransactionType::Swap, TransactionState::Reverted));
        assert_eq!(
            transaction.swap_metadata(),
            Some(TransactionSwapMetadata::new(
                AssetId::from_token(Chain::Solana, "LinkhB3afbBKb2EQQu7s7umdZceV3wcvAUJhQAfQ23L"),
                BigUint::from(3_000_000_000u64),
                SOLANA_USDC_ASSET_ID.clone(),
                BigUint::from(43_566_233u64),
                SwapProvider::Jupiter,
            ))
        );

        let native_output = map_reverted_transaction(load_json_rpc_result(include_str!("../../../testdata/swap_jupiter_new_token_account_rent.json"))).unwrap();

        assert_eq!(
            native_output.swap_metadata(),
            Some(TransactionSwapMetadata::new(
                AssetId::from_token(Chain::Solana, "CASHx9KJUStyftLFWGvEVf59SGeG9sh5FfcnZMVPCASH"),
                BigUint::from(100_000u64),
                Chain::Solana.as_asset_id(),
                BigUint::from(812_352u64),
                SwapProvider::Jupiter,
            ))
        );
    }

    #[test]
    fn test_parse_reverted_shared_accounts_route_v2() {
        let mut transaction: SingleTransaction = load_json_rpc_result(include_str!("../../../testdata/mayan_deposit_jupiter_route.json"));
        let message = &mut transaction.transaction.message;
        let jupiter = message.account_keys.iter().position(|key| key == JUPITER_PROGRAM_ID).unwrap();
        message.instructions.retain(|instruction| instruction.program_id_index == jupiter);

        assert_eq!(
            map_reverted_transaction(transaction).unwrap().swap_metadata(),
            Some(TransactionSwapMetadata::new(
                Chain::Solana.as_asset_id(),
                BigUint::from(10_000_000u64),
                AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                BigUint::from(1_188_331u64),
                SwapProvider::Jupiter,
            ))
        );
    }

    #[test]
    fn test_parse_reverted_cross_chain_route() {
        let transaction = map_reverted_transaction(load_json_rpc_result(include_str!("../../../testdata/mayan_deposit_jupiter_route.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(transaction.contract.as_deref(), Some(MAYAN_CPI_PROXY_PROGRAM_ID));
    }
}
