use std::{fmt::Debug, sync::Arc};

use gem_client::Client;
use gem_crypto::random;
use gem_solana::{
    AccountMeta, Instruction, Pubkey, SolanaAddress,
    anchor::global_discriminator,
    associated_token::get_associated_token_address_with_program_id,
    find_program_address,
    instructions::{
        program_ids,
        swap::{MAYAN_MCTP_INIT_BRIDGE_LEDGER, MAYAN_MCTP_INIT_ORDER_LEDGER},
    },
};
use strum::IntoStaticStr;

use super::redeem_relayer_fee;
use crate::{
    Quote, RpcProvider, SwapperError, SwapperQuoteData,
    mayan::{
        cctp_domain::CCTP_TOKEN_DECIMALS,
        client::MayanClient,
        constants::{MAYAN_LOOKUP_TABLE_SOLANA, MAYAN_MCTP_PROGRAM_ID},
        model::{GetSwapSolanaParams, MayanMctpQuote, QuoteType, SolanaClientSwap},
        tx_builder::{
            address::native_address_to_bytes32,
            amount::{fractional_amount, gas_drop_amount, min_amount_out, optional_bps_u8, required_u64, value_to_query},
            route::quote_destination_address,
            solana::{SolanaLedgerDeposit, append_client_swap_instructions, append_ledger_deposit_instructions, solana_error, wrap_instruction_in_cpi_proxy},
        },
        wormhole_chain::{WormholeChain, id_for_name as wormhole_chain_id},
    },
    solana_dex::SolanaTransaction,
};

const LEDGER_ORDER_SEED: &[u8] = b"LEDGER_ORDER";
const LEDGER_BRIDGE_SEED: &[u8] = b"LEDGER_BRIDGE";
const MCTP_MODE_WITH_FEE: u8 = 1;
const MCTP_MODE_LOCK_FEE: u8 = 2;
const MCTP_MODE_SWAP: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, IntoStaticStr)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
enum BridgeMode {
    WithFee,
    LockFee,
}

impl BridgeMode {
    fn for_route(route: &MayanMctpQuote) -> Self {
        if route.cheaper_chain.as_deref() == Some(WormholeChain::Solana.as_ref()) { Self::LockFee } else { Self::WithFee }
    }

    const fn ledger_mode(self) -> u8 {
        match self {
            Self::WithFee => MCTP_MODE_WITH_FEE,
            Self::LockFee => MCTP_MODE_LOCK_FEE,
        }
    }
}

struct MctpBuildContext {
    user: Pubkey,
    relayer: Pubkey,
    ledger: Pubkey,
    ledger_account: Pubkey,
    random_key: Pubkey,
    mctp_input_mint: Pubkey,
    mctp_input_contract: String,
    destination_address: String,
    token_out: String,
    referrer_address: Option<String>,
    bridge_mode: BridgeMode,
}

impl MctpBuildContext {
    fn new(quote: &Quote, route: &MayanMctpQuote) -> Result<Self, SwapperError> {
        if route.to_chain == WormholeChain::Solana.as_ref() {
            return Err(SwapperError::NotSupportedChain);
        }

        let wallet_address = quote.request.wallet_address.as_str();
        let relayer_address = route.relayer.as_deref().unwrap_or(wallet_address);
        if relayer_address != wallet_address {
            return Err(SwapperError::InvalidRoute);
        }

        let user: Pubkey = SolanaAddress::parse(wallet_address).map_err(solana_error)?.into();
        let relayer: Pubkey = SolanaAddress::parse(relayer_address).map_err(solana_error)?.into();
        let mctp_program: Pubkey = SolanaAddress::parse(MAYAN_MCTP_PROGRAM_ID).map_err(solana_error)?.into();
        let mctp_input_contract = route.mctp_input_contract.clone().ok_or(SwapperError::InvalidRoute)?;
        let mctp_input_mint: Pubkey = SolanaAddress::parse(&mctp_input_contract).map_err(solana_error)?.into();
        let random_key = random_pubkey()?;
        let seed_prefix = if route.has_auction == Some(true) { LEDGER_ORDER_SEED } else { LEDGER_BRIDGE_SEED };
        let (ledger, _) = find_program_address(&mctp_program, &[seed_prefix, user.as_bytes(), random_key.as_bytes()]).map_err(solana_error)?;
        let ledger_account = get_associated_token_address_with_program_id(&ledger, &mctp_input_mint, &program_ids::token_program()).map_err(solana_error)?;
        let destination_address = quote_destination_address(quote).to_string();
        let token_out = mctp_token_out(route)?.to_string();
        let referrer_address = route.destination_referrer_address()?;
        let bridge_mode = BridgeMode::for_route(route);

        Ok(Self {
            user,
            relayer,
            ledger,
            ledger_account,
            random_key,
            mctp_input_mint,
            mctp_input_contract,
            destination_address,
            token_out,
            referrer_address,
            bridge_mode,
        })
    }
}

pub async fn build_quote_data<C>(client: &MayanClient<C>, quote: &Quote, route: &MayanMctpQuote, rpc_provider: Arc<dyn RpcProvider>) -> Result<SwapperQuoteData, SwapperError>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    let transaction = build(client, quote, route).await?;
    transaction.quote_data(&quote.request.wallet_address, rpc_provider).await
}

async fn build<C>(client: &MayanClient<C>, quote: &Quote, route: &MayanMctpQuote) -> Result<SolanaTransaction, SwapperError>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    let context = MctpBuildContext::new(quote, route)?;
    let mut instructions = Vec::new();
    let mut lookup_table_addresses = vec![MAYAN_LOOKUP_TABLE_SOLANA.to_string()];

    if route.from_token.contract.as_str() == context.mctp_input_contract.as_str() {
        add_direct_mctp_instructions(route, &context, &mut instructions)?;
    } else {
        lookup_table_addresses.extend(add_swap_instructions(client, quote, route, &context, &mut instructions).await?);
    }

    Ok(SolanaTransaction::new(instructions, lookup_table_addresses))
}

fn add_direct_mctp_instructions(route: &MayanMctpQuote, context: &MctpBuildContext, instructions: &mut Vec<Instruction>) -> Result<(), SwapperError> {
    let amount = route.effective_amount_in64.parse::<u64>()?;
    append_ledger_deposit_instructions(
        instructions,
        SolanaLedgerDeposit {
            user: &context.user,
            relayer: &context.relayer,
            ledger: &context.ledger,
            ledger_account: &context.ledger_account,
            mint: &context.mctp_input_mint,
            amount,
            suggested_priority_fee: route.suggested_priority_fee,
        },
    )?;

    add_ledger_instruction(route, context, amount, instructions)
}

async fn add_swap_instructions<C>(client: &MayanClient<C>, quote: &Quote, route: &MayanMctpQuote, context: &MctpBuildContext, instructions: &mut Vec<Instruction>) -> Result<Vec<String>, SwapperError>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    let min_middle_amount = route.min_middle_amount.as_ref().ok_or(SwapperError::InvalidRoute)?;
    let deposit_mode = if route.has_auction == Some(true) { "SWAP" } else { context.bridge_mode.into() };
    let swap: SolanaClientSwap = client
        .get_swap_solana(GetSwapSolanaParams::new(
            route,
            value_to_query(min_middle_amount)?,
            context.mctp_input_contract.clone(),
            quote.request.wallet_address.clone(),
            deposit_mode,
            context.referrer_address.clone(),
            context.ledger.to_string(),
        ))
        .await?;

    let lookup_table_addresses = append_client_swap_instructions(instructions, swap, &context.user, &context.relayer, &context.ledger_account, &route.from_token.contract, &route.effective_amount_in64)?;

    add_ledger_instruction(route, context, fractional_amount(min_middle_amount, CCTP_TOKEN_DECIMALS)?, instructions)?;

    Ok(lookup_table_addresses)
}

fn add_ledger_instruction(route: &MayanMctpQuote, context: &MctpBuildContext, amount_in_min64: u64, instructions: &mut Vec<Instruction>) -> Result<(), SwapperError> {
    if route.has_auction == Some(true) {
        instructions.push(wrap_instruction_in_cpi_proxy(create_mctp_swap_ledger_instruction(route, context, amount_in_min64)?)?);
    } else {
        instructions.push(wrap_instruction_in_cpi_proxy(create_mctp_bridge_ledger_instruction(route, context, amount_in_min64)?)?);
    }
    Ok(())
}

fn create_mctp_bridge_ledger_instruction(route: &MayanMctpQuote, context: &MctpBuildContext, amount_in_min64: u64) -> Result<Instruction, SwapperError> {
    let destination_chain_id = wormhole_chain_id(&route.to_chain)?;
    let mctp_program = SolanaAddress::parse(MAYAN_MCTP_PROGRAM_ID).map_err(solana_error)?.into();
    let data = bridge_ledger_data(route, context, amount_in_min64, destination_chain_id)?;
    Ok(Instruction {
        program_id: mctp_program,
        accounts: vec![
            AccountMeta::new_signer_writable(context.user),
            AccountMeta::new_writable(context.ledger),
            AccountMeta::new_readonly(context.ledger_account),
            AccountMeta::new_readonly(mctp_program),
            AccountMeta::new_readonly(context.mctp_input_mint),
            AccountMeta::new_readonly(program_ids::system_program()),
            AccountMeta::new_signer_writable(context.relayer),
            AccountMeta::new_readonly(mctp_referrer_pubkey(route)?),
        ],
        data,
    })
}

fn create_mctp_swap_ledger_instruction(route: &MayanMctpQuote, context: &MctpBuildContext, amount_in_min64: u64) -> Result<Instruction, SwapperError> {
    let destination_chain_id = wormhole_chain_id(&route.to_chain)?;
    let mctp_program = SolanaAddress::parse(MAYAN_MCTP_PROGRAM_ID).map_err(solana_error)?.into();
    let mut data = bridge_ledger_data(route, context, amount_in_min64, destination_chain_id)?;
    data[..8].copy_from_slice(&global_discriminator(MAYAN_MCTP_INIT_ORDER_LEDGER));
    data[8 + 32 + 8 + 8 + 8 + 8 + 2 + 32] = MCTP_MODE_SWAP;
    data.extend_from_slice(&native_address_to_bytes32(&context.token_out, destination_chain_id)?);
    data.extend_from_slice(&min_amount_out(&route.min_amount_out, route.to_token.decimals, &route.to_chain, &QuoteType::Mctp)?.to_le_bytes());
    data.extend_from_slice(&route.deadline()?.to_le_bytes());
    data.extend_from_slice(mctp_referrer_pubkey(route)?.as_bytes());
    data.push(optional_bps_u8(route.referrer_bps)?);

    Ok(Instruction {
        program_id: mctp_program,
        accounts: vec![
            AccountMeta::new_signer_writable(context.user),
            AccountMeta::new_writable(context.ledger),
            AccountMeta::new_readonly(context.ledger_account),
            AccountMeta::new_readonly(context.mctp_input_mint),
            AccountMeta::new_readonly(program_ids::system_program()),
            AccountMeta::new_signer_writable(context.relayer),
        ],
        data,
    })
}

fn bridge_ledger_data(route: &MayanMctpQuote, context: &MctpBuildContext, amount_in_min64: u64, destination_chain_id: u16) -> Result<Vec<u8>, SwapperError> {
    let mut data = Vec::new();
    data.extend_from_slice(&global_discriminator(MAYAN_MCTP_INIT_BRIDGE_LEDGER));
    data.extend_from_slice(&native_address_to_bytes32(&context.destination_address, destination_chain_id)?);
    data.extend_from_slice(&amount_in_min64.to_le_bytes());
    data.extend_from_slice(&gas_drop_amount(&route.gas_drop, &route.to_chain, &QuoteType::Mctp, false)?.to_le_bytes());
    data.extend_from_slice(&redeem_relayer_fee(route)?.to_le_bytes());
    data.extend_from_slice(&required_u64(route.solana_relayer_fee64.as_deref())?.to_le_bytes());
    data.extend_from_slice(&destination_chain_id.to_le_bytes());
    data.extend_from_slice(context.random_key.as_bytes());
    data.push(context.bridge_mode.ledger_mode());
    Ok(data)
}

fn mctp_token_out(route: &MayanMctpQuote) -> Result<&str, SwapperError> {
    if route.to_chain == WormholeChain::Sui.as_ref() {
        return route.to_token.verified_address.as_deref().ok_or(SwapperError::InvalidRoute);
    }
    Ok(&route.to_token.contract)
}

fn mctp_referrer_pubkey(route: &MayanMctpQuote) -> Result<Pubkey, SwapperError> {
    let Some(address) = route.destination_referrer_address()? else {
        return Ok(program_ids::system_program());
    };
    let chain_id = wormhole_chain_id(&route.to_chain)?;
    Ok(Pubkey::new(native_address_to_bytes32(&address, chain_id)?))
}

fn random_pubkey() -> Result<Pubkey, SwapperError> {
    Ok(Pubkey::new(random::bytes::<32>()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use primitives::{Chain, asset_constants::SOLANA_USDC_TOKEN_ID};

    #[test]
    fn test_create_mctp_bridge_ledger_instruction() {
        let mut quote = Quote::mock(Chain::Solana, Some(SOLANA_USDC_TOKEN_ID));
        quote.request.wallet_address = "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy".to_string();
        quote.request.destination_address = "0xa9bd0493f9bd1f792a4aedc1f99d54535a75a46c38fd56a8f2c6b7c8d75817a1".to_string();
        let route = MayanMctpQuote::mock_solana_to_sui();
        let context = MctpBuildContext::new(&quote, &route).unwrap();
        let instruction = create_mctp_bridge_ledger_instruction(&route, &context, 1_000_000).unwrap();

        assert_eq!(instruction.program_id.to_string(), MAYAN_MCTP_PROGRAM_ID);
        assert_eq!(instruction.accounts.len(), 8);
        assert_eq!(instruction.accounts[3].pubkey.to_string(), MAYAN_MCTP_PROGRAM_ID);
        assert_eq!(instruction.accounts[4].pubkey.to_string(), SOLANA_USDC_TOKEN_ID);
        assert_eq!(instruction.accounts[7].pubkey, mctp_referrer_pubkey(&route).unwrap());
        assert_eq!(&instruction.data[..8], global_discriminator(MAYAN_MCTP_INIT_BRIDGE_LEDGER).as_slice());
        assert_eq!(instruction.data[8 + 32 + 8 + 8 + 8 + 8 + 2 + 32], MCTP_MODE_WITH_FEE);
    }

    #[test]
    fn test_create_mctp_swap_ledger_instruction_uses_order_discriminator() {
        let mut quote = Quote::mock(Chain::Solana, Some(SOLANA_USDC_TOKEN_ID));
        quote.request.wallet_address = "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy".to_string();
        quote.request.destination_address = "0xa9bd0493f9bd1f792a4aedc1f99d54535a75a46c38fd56a8f2c6b7c8d75817a1".to_string();
        let mut route = MayanMctpQuote::mock_solana_to_sui();
        route.has_auction = Some(true);
        let context = MctpBuildContext::new(&quote, &route).unwrap();
        let instruction = create_mctp_swap_ledger_instruction(&route, &context, 1_000_000).unwrap();

        assert_eq!(instruction.program_id.to_string(), MAYAN_MCTP_PROGRAM_ID);
        assert_eq!(instruction.accounts.len(), 6);
        assert_eq!(&instruction.data[..8], global_discriminator(MAYAN_MCTP_INIT_ORDER_LEDGER).as_slice());
        assert_eq!(instruction.data[8 + 32 + 8 + 8 + 8 + 8 + 2 + 32], MCTP_MODE_SWAP);
    }
}
