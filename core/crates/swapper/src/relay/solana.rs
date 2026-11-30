use std::sync::Arc;

use gem_solana::{HexInstructionData, MAX_COMPUTE_UNIT_LIMIT, compute_budget, decode_instructions, instructions::program_ids::compute_budget_program};

use super::model::SolanaStepData;
use crate::{SwapperError, SwapperQuoteData, alien::RpcProvider, solana_dex::SolanaTransaction};

const LIMIT_BUFFER_PERCENT: u32 = 25;

pub async fn build_quote_data(wallet_address: &str, step: &SolanaStepData, rpc_provider: Arc<dyn RpcProvider>) -> Result<SwapperQuoteData, SwapperError> {
    transaction(step)?.quote_data(wallet_address, rpc_provider).await
}

fn transaction(step: &SolanaStepData) -> Result<SolanaTransaction, SwapperError> {
    let mut instructions = decode_instructions::<HexInstructionData>(step.instructions.clone()).map_err(SwapperError::transaction_error)?;
    for instruction in &mut instructions {
        if instruction.program_id == compute_budget_program()
            && let Some(limit) = compute_budget::parse_compute_unit_limit_data(&instruction.data)
        {
            let limit = limit.saturating_add(limit.saturating_mul(LIMIT_BUFFER_PERCENT).div_ceil(100)).min(MAX_COMPUTE_UNIT_LIMIT);
            instruction.data = compute_budget::set_compute_unit_limit(limit).data;
        }
    }
    Ok(SolanaTransaction::new(instructions, step.address_lookup_table_addresses.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay::model::RelayQuoteResponse;
    use gem_solana::{AddressLookupTableAccount, Pubkey, decode_transaction};
    use num_bigint::BigUint;
    use primitives::contract_constants::SOLANA_RELAY_DEPOSITORY_PROGRAM_ID;
    use primitives::hex;

    #[test]
    fn test_build_transaction() {
        let response: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_sol_to_base_usdc.json")).unwrap();
        let step = response.get_solana_step().unwrap();

        let quote_data = transaction(step).unwrap().encode("4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T", &[]).unwrap();
        crate::contract_check::verify_solana_programs(&quote_data.data, &crate::relay::contracts::contracts(primitives::Chain::Solana).targets).unwrap();

        let transaction = decode_transaction(&quote_data.data).unwrap();
        assert_eq!(transaction.num_required_signatures(), 1);
        assert_eq!(transaction.get_compute_unit_price(), Some(0));
        assert_eq!(transaction.get_compute_unit_limit(), None);
        assert_eq!(quote_data.gas_limit, None);
        assert!(quote_data.to.is_empty());
        assert_eq!(quote_data.value, BigUint::ZERO);
        assert!(quote_data.approval.is_none());

        let instructions = decode_instructions::<HexInstructionData>(step.instructions.clone()).unwrap();
        assert_eq!(instructions[0].program_id.to_base58(), SOLANA_RELAY_DEPOSITORY_PROGRAM_ID);
        assert_eq!(instructions[0].data, hex::decode("0d9e0ddf5fd51c0600e1f50500000000d8f6831d9a771a5b031cc86256987f54a9759e6107db24b07ec66eef4e555055").unwrap());
    }

    #[test]
    fn test_compute_unit_limit_with_buffer() {
        let response: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_sol_to_base_usdc.json")).unwrap();
        for (quoted, expected) in [(25_224, 31_530), (25_225, 31_532), (u32::MAX, MAX_COMPUTE_UNIT_LIMIT)] {
            let mut step = response.get_solana_step().unwrap().clone();
            step.instructions.insert(
                0,
                gem_solana::models::SolanaInstruction {
                    program_id: gem_solana::COMPUTE_BUDGET_PROGRAM_ID.to_string(),
                    accounts: vec![],
                    data: hex::encode(compute_budget::set_compute_unit_limit(quoted).data),
                },
            );
            let quote_data = transaction(&step).unwrap().encode("4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T", &[]).unwrap();
            assert_eq!(quote_data.gas_limit, Some(expected.to_string()));
            assert_eq!(decode_transaction(&quote_data.data).unwrap().get_compute_unit_limit(), Some(expected));
        }
    }

    #[test]
    fn test_build_transaction_through_jupiter() {
        let response: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_cbbtc_to_base_usdc.json")).unwrap();
        let step = response.get_solana_step().unwrap();
        let mut accounts = Vec::new();
        for account in decode_instructions::<HexInstructionData>(step.instructions.clone()).unwrap().into_iter().flat_map(|instruction| instruction.accounts) {
            if !account.is_signer && !accounts.contains(&account.pubkey) {
                accounts.push(account.pubkey);
            }
        }
        let lookup_table = AddressLookupTableAccount::new(Pubkey::new([7; 32]), accounts);

        let quote_data = transaction(step).unwrap().encode("4Nd1mBQtrMJVYVfKf2PJy9NZUZdTAsp7D4xWLs4gDB4T", &[lookup_table]).unwrap();

        crate::contract_check::verify_solana_programs(&quote_data.data, &crate::relay::contracts::contracts(primitives::Chain::Solana).targets).unwrap();
    }
}
