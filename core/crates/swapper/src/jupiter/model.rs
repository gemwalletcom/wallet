use std::collections::BTreeMap;

use gem_solana::Pubkey;
use gem_solana::models::SolanaInstruction;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BuildRequest {
    pub input_mint: String,
    pub output_mint: String,
    pub amount: String,
    pub taker: String,
    pub slippage_bps: u32,
    pub platform_fee_bps: u32,
    pub fee_account: String,
    pub max_accounts: u8,
    pub transaction_version: u8,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BuildResponse {
    pub out_amount: String,
    pub slippage_bps: u32,
    pub compute_budget_instructions: Vec<SolanaInstruction>,
    pub setup_instructions: Vec<SolanaInstruction>,
    pub swap_instruction: SolanaInstruction,
    pub cleanup_instruction: Option<SolanaInstruction>,
    pub other_instructions: Vec<SolanaInstruction>,
    pub tip_instruction: Option<SolanaInstruction>,
    pub addresses_by_lookup_table_address: Option<BTreeMap<Pubkey, Vec<Pubkey>>>,
    pub blockhash_with_metadata: BlockhashWithMetadata,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct BlockhashWithMetadata {
    pub blockhash: [u8; 32],
}
