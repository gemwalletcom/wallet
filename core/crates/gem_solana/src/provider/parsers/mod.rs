mod jupiter;
mod mayan;
mod meteora;
mod okx;
mod orca;
mod pump_swap;
mod raydium;
mod relay;

use chain_traits::transaction_parser::{ParseContext as GenericParseContext, TransactionParser, parse_transaction};
use gem_encoding::decode_base58;
use num_bigint::BigUint;

use crate::{
    JUPITER_PROGRAM_ID, METEORA_DAMM_V2_PROGRAM_ID, METEORA_DLMM_PROGRAM_ID, OKX_DEX_V2_PROGRAM_ID, ORCA_WHIRLPOOL_PROGRAM_ID, PUMP_AMM_PROGRAM_ID, RAYDIUM_AMM_PROGRAM_ID, RAYDIUM_CLMM_PROGRAM_ID, RAYDIUM_CPMM_PROGRAM_ID,
    WSOL_TOKEN_ADDRESS,
    instructions::swap::SwapAmounts,
    models::{BlockTransaction, Instruction},
};
use primitives::{AssetId, Chain, DateTime, SwapProvider, Transaction, TransactionSwapMetadata, TransactionType, swap::HUNDRED_PERCENT_IN_BPS};

use self::jupiter::JupiterParser;
use self::mayan::MayanParser;
use self::meteora::MeteoraParser;
use self::okx::OkxParser;
use self::orca::OrcaParser;
use self::pump_swap::PumpSwapParser;
use self::raydium::RaydiumParser;
use self::relay::RelayParser;

pub(super) const SWAP_PROGRAMS: &[(SwapProvider, &str)] = &[
    (SwapProvider::Jupiter, JUPITER_PROGRAM_ID),
    (SwapProvider::Okx, OKX_DEX_V2_PROGRAM_ID),
    (SwapProvider::Orca, ORCA_WHIRLPOOL_PROGRAM_ID),
    (SwapProvider::RaydiumClmm, RAYDIUM_CLMM_PROGRAM_ID),
    (SwapProvider::RaydiumClmm, RAYDIUM_CPMM_PROGRAM_ID),
    (SwapProvider::RaydiumClmm, RAYDIUM_AMM_PROGRAM_ID),
    (SwapProvider::PumpSwap, PUMP_AMM_PROGRAM_ID),
    (SwapProvider::MeteoraDammV2, METEORA_DAMM_V2_PROGRAM_ID),
    (SwapProvider::MeteoraDammV2, METEORA_DLMM_PROGRAM_ID),
];

struct ParseMetadata<'a> {
    memo: Option<&'a str>,
}

type ParseContext<'a> = GenericParseContext<'a, BlockTransaction, ParseMetadata<'a>>;
type ProtocolParser = dyn for<'a> TransactionParser<ParseContext<'a>, Transaction>;
type SwapRequestDecoder = for<'a> fn(&'a BlockTransaction, &str, &Instruction, &[u8]) -> Option<SwapRequest<'a>>;

struct SwapRequest<'a> {
    from_mint: &'a str,
    to_mint: &'a str,
    amounts: SwapAmounts,
}

impl<'a> SwapRequest<'a> {
    fn by_mints(transaction: &'a BlockTransaction, instruction: &Instruction, from: usize, to: usize, amounts: SwapAmounts) -> Option<Self> {
        Some(Self {
            from_mint: transaction.instruction_account(instruction, from)?,
            to_mint: transaction.instruction_account(instruction, to)?,
            amounts,
        })
    }

    fn by_token_accounts(transaction: &'a BlockTransaction, instruction: &Instruction, from: usize, to: usize, amounts: SwapAmounts) -> Option<Self> {
        Some(Self {
            from_mint: transaction.instruction_token_account(instruction, from)?.mint,
            to_mint: transaction.instruction_token_account(instruction, to)?.mint,
            amounts,
        })
    }
}

trait ParseContextExt {
    fn make_swap_transaction(&self, from: String, program_id: &str, asset_id: AssetId, value: BigUint) -> Option<Transaction>;
    fn is_reverted_call(&self, programs: &[&str]) -> bool;
    fn requested_swap(&self, decode: SwapRequestDecoder) -> Option<(&'static str, TransactionSwapMetadata)>;
    fn make_swap_request_transaction(&self, decode: SwapRequestDecoder) -> Option<Transaction>;
}

impl ParseContextExt for ParseContext<'_> {
    fn make_swap_transaction(&self, from: String, program_id: &str, asset_id: AssetId, value: BigUint) -> Option<Transaction> {
        Some(Transaction::new(
            self.transaction.transaction.signatures.first()?.clone(),
            asset_id,
            from,
            program_id.to_string(),
            Some(program_id.to_string()),
            TransactionType::Swap,
            self.transaction.state(),
            self.transaction.fee(),
            Chain::Solana.as_asset_id(),
            value,
            self.metadata.memo.map(str::to_owned),
            None,
            self.created_at,
        ))
    }

    fn is_reverted_call(&self, programs: &[&str]) -> bool {
        let transaction = self.transaction;
        transaction.meta.has_error()
            && transaction
                .transaction
                .message
                .instructions
                .iter()
                .any(|instruction| transaction.instruction_program(instruction).is_some_and(|program| programs.contains(&program)))
    }

    fn requested_swap(&self, decode: SwapRequestDecoder) -> Option<(&'static str, TransactionSwapMetadata)> {
        let transaction = self.transaction;
        transaction.transaction.message.instructions.iter().find_map(|instruction| {
            let (provider, program_id) = SWAP_PROGRAMS.iter().copied().find(|(_, program_id)| transaction.instruction_program(instruction) == Some(*program_id))?;
            let SwapRequest { from_mint, to_mint, amounts } = decode(transaction, program_id, instruction, &decode_base58(&instruction.data).ok()?)?;
            let metadata = TransactionSwapMetadata::new(mint_asset_id(from_mint), BigUint::from(amounts.amount_in), mint_asset_id(to_mint), BigUint::from(amounts.minimum_out), provider);
            Some((program_id, metadata))
        })
    }

    fn make_swap_request_transaction(&self, decode: SwapRequestDecoder) -> Option<Transaction> {
        let (program_id, metadata) = self.requested_swap(decode)?;
        swap_transaction(self.transaction, program_id, metadata, self.metadata.memo.map(str::to_owned), self.created_at)
    }
}

fn quoted_minimum_out(quoted_out: u64, slippage_bps: u16) -> u64 {
    let basis = u64::from(HUNDRED_PERCENT_IN_BPS);
    let kept = basis.saturating_sub(u64::from(slippage_bps));
    quoted_out / basis * kept + quoted_out % basis * kept / basis
}

pub(super) fn mint_asset_id(mint: &str) -> AssetId {
    match mint {
        WSOL_TOKEN_ADDRESS => Chain::Solana.as_asset_id(),
        _ => AssetId::from_token(Chain::Solana, mint),
    }
}

pub(super) fn swap_transaction(transaction: &BlockTransaction, program_id: &str, metadata: TransactionSwapMetadata, memo: Option<String>, created_at: DateTime) -> Option<Transaction> {
    let sender = transaction.transaction.message.account_keys.first()?;
    Some(Transaction::new(
        transaction.transaction.signatures.first()?.clone(),
        metadata.from.asset_id.clone(),
        sender.clone(),
        sender.clone(),
        Some(program_id.to_string()),
        TransactionType::Swap,
        transaction.state(),
        transaction.fee(),
        Chain::Solana.as_asset_id(),
        metadata.from.value.clone(),
        memo,
        serde_json::to_value(metadata).ok(),
        created_at,
    ))
}

pub(super) struct ProtocolParsers;

impl ProtocolParsers {
    fn cross_chain_parsers() -> [&'static ProtocolParser; 2] {
        [&MayanParser, &RelayParser]
    }

    fn swap_parsers() -> [&'static ProtocolParser; 6] {
        [&JupiterParser, &OkxParser, &OrcaParser, &RaydiumParser, &PumpSwapParser, &MeteoraParser]
    }

    pub(super) fn map_transaction(transaction: &BlockTransaction, created_at: DateTime, memo: Option<&str>) -> Option<Transaction> {
        let context = ParseContext::new(transaction, created_at, ParseMetadata { memo });
        let cross_chain_parsers = Self::cross_chain_parsers();
        if cross_chain_parsers.iter().any(|parser| parser.matches(&context)) {
            return parse_transaction(&context, cross_chain_parsers);
        }

        parse_transaction(&context, Self::swap_parsers())
    }
}
