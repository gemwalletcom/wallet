use std::collections::HashSet;

use gem_encoding::decode_base58;
use num_bigint::{BigUint, Sign};

use crate::{
    ASSOCIATED_TOKEN_ACCOUNT_PROGRAM, COMPUTE_BUDGET_PROGRAM_ID, JUPITER_PROGRAM_ID, MEMO_PROGRAM_ID, METAPLEX_CORE_PROGRAM, METAPLEX_PROGRAM, METEORA_DAMM_V2_PROGRAM_ID, METEORA_DLMM_PROGRAM_ID, OKX_DEX_V2_PROGRAM_ID,
    ORCA_WHIRLPOOL_PROGRAM_ID, PUMP_AMM_PROGRAM_ID, RAYDIUM_AMM_PROGRAM_ID, RAYDIUM_CLMM_PROGRAM_ID, RAYDIUM_CPMM_PROGRAM_ID, STAKE_PROGRAM_ID, SYSTEM_PROGRAM_ID, SYSTEM_PROGRAMS, TOKEN_PROGRAM, TOKEN_PROGRAM_2022, WSOL_TOKEN_ADDRESS,
    constants::STAKE_ACCOUNT_SPACE,
    instructions::{stake, system},
    models::{BlockTransaction, BlockTransactions, Instruction, SingleTransaction, TokenBalance, TokenBalanceChange, TransactionSignature},
};
use primitives::solana_rent::rent_exempt_minimum_at_slot;
use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{
    AssetId, Chain, DateTime, NFTAssetId, OptionStringExt, SwapProvider, Transaction, TransactionNFTTransferMetadata, TransactionState, TransactionSwapMetadata, TransactionSwapReferralFee, TransactionType, swap::SOLANA_REFERRAL_ADDRESS,
};

use super::parsers::ProtocolParsers;
use chain_traits::{TransactionIdRequest, TransactionsResult};

const CHAIN: Chain = Chain::Solana;
const SWAP_PROGRAMS: &[(SwapProvider, &str)] = &[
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
const MPL_CORE_TRANSFER_V1: u8 = 14;
const MPL_TOKEN_METADATA_TRANSFER_V1: u8 = 49;
const MPL_TOKEN_METADATA_MINT_ACCOUNT_INDEX: usize = 4;
const SPL_TRANSFER: u8 = 3;
const SPL_TRANSFER_CHECKED: u8 = 12;
const SPL_TRANSFER_CHECKED_MINT_ACCOUNT_INDEX: usize = 1;

struct StakeAction {
    transaction_type: TransactionType,
    from: String,
    to: String,
    value: BigUint,
}

struct MetaplexCoreNftTransfer {
    sender: String,
    new_owner: String,
    asset: String,
    collection: String,
}

fn map_memo(transaction: &BlockTransaction) -> Option<String> {
    transaction.transaction.message.instructions.iter().find_map(|instruction| {
        if transaction.instruction_program(instruction) != Some(MEMO_PROGRAM_ID) {
            return None;
        }
        String::from_utf8(decode_base58(&instruction.data).ok()?).ok().non_empty()
    })
}

fn map_native_transfers(transaction: &BlockTransaction) -> Option<Vec<TransactionAssetTransfer>> {
    let mut transfers = Vec::new();
    for instruction in &transaction.transaction.message.instructions {
        match transaction.instruction_program(instruction)? {
            COMPUTE_BUDGET_PROGRAM_ID | MEMO_PROGRAM_ID => {}
            SYSTEM_PROGRAM_ID => {
                let data = decode_base58(&instruction.data).ok()?;
                if system::is_advance_nonce_account_data(&data) {
                    continue;
                }
                transfers.push(TransactionAssetTransfer {
                    asset_id: CHAIN.as_asset_id(),
                    from: transaction.instruction_signer(instruction, 0)?.clone(),
                    to: transaction.instruction_account(instruction, 1)?.clone(),
                    value: BigUint::from(system::transfer_lamports(&data)?),
                });
            }
            _ => return None,
        }
    }
    Some(transfers)
}

fn is_token_pair_transaction(transaction: &BlockTransaction) -> bool {
    let meta = &transaction.meta;
    let Some(first) = meta.pre_token_balances.first() else {
        return false;
    };
    transaction.transaction.message.account_keys.iter().any(|key| key == TOKEN_PROGRAM || key == TOKEN_PROGRAM_2022)
        && meta.pre_token_balances.len() <= 2
        && meta.post_token_balances.len() == 2
        && meta.pre_token_balances.iter().chain(&meta.post_token_balances).all(|balance| balance.mint == first.mint)
}

fn map_token_transfer_instructions(transaction: &BlockTransaction) -> Option<Vec<TransactionAssetTransfer>> {
    let mut transfers = Vec::new();
    for instruction in &transaction.transaction.message.instructions {
        let data = decode_base58(&instruction.data).ok()?;
        match transaction.instruction_program(instruction)? {
            COMPUTE_BUDGET_PROGRAM_ID | MEMO_PROGRAM_ID | ASSOCIATED_TOKEN_ACCOUNT_PROGRAM => {}
            SYSTEM_PROGRAM_ID if system::is_advance_nonce_account_data(&data) => {}
            TOKEN_PROGRAM | TOKEN_PROGRAM_2022 => transfers.push(map_token_transfer_instruction(transaction, instruction, &data)?),
            _ => return None,
        }
    }
    Some(transfers)
}

fn map_token_transfer_instruction(transaction: &BlockTransaction, instruction: &Instruction, data: &[u8]) -> Option<TransactionAssetTransfer> {
    let (code, amount) = data.split_first()?;
    let destination_position = match *code {
        SPL_TRANSFER => 1,
        SPL_TRANSFER_CHECKED => 2,
        _ => return None,
    };
    let source = token_account_balance(transaction, instruction, 0)?;
    Some(TransactionAssetTransfer {
        asset_id: AssetId::from_token(CHAIN, &source.mint),
        from: source.owner.clone(),
        to: token_account_owner(transaction, instruction, destination_position)?,
        value: BigUint::from(u64::from_le_bytes(*amount.first_chunk::<8>()?)),
    })
}

fn token_account_balance<'a>(transaction: &'a BlockTransaction, instruction: &Instruction, position: usize) -> Option<&'a TokenBalance> {
    let account_index = i64::from(*instruction.accounts.get(position)?);
    let meta = &transaction.meta;
    meta.pre_token_balances.iter().chain(&meta.post_token_balances).find(|balance| balance.account_index == account_index)
}

fn token_account_owner(transaction: &BlockTransaction, instruction: &Instruction, position: usize) -> Option<String> {
    if let Some(balance) = token_account_balance(transaction, instruction, position) {
        return Some(balance.owner.clone());
    }
    let account = transaction.instruction_account(instruction, position)?;
    transaction.transaction.message.instructions.iter().find_map(|create| {
        if transaction.instruction_program(create) != Some(ASSOCIATED_TOKEN_ACCOUNT_PROGRAM) || transaction.instruction_account(create, 1) != Some(account) {
            return None;
        }
        transaction.instruction_account(create, 2).cloned()
    })
}

fn map_token_transfers(transaction: &BlockTransaction) -> Option<Vec<TransactionAssetTransfer>> {
    if transaction.meta.has_error() {
        return map_token_transfer_instructions(transaction).filter(|transfers| transfers.iter().all(|transfer| transaction.is_signer(&transfer.from)));
    }
    if !is_token_pair_transaction(transaction) {
        map_token_transfer_instructions(transaction)?;
    }

    let meta = &transaction.meta;
    let mut owners = HashSet::new();
    let changes = meta
        .post_token_balances
        .iter()
        .chain(&meta.pre_token_balances)
        .map(|balance| balance.owner.as_str())
        .filter(|owner| owners.insert(*owner))
        .flat_map(|owner| meta.get_token_balance_changes_by_owner(owner).into_iter().map(move |change| (owner, change)))
        .collect::<Vec<_>>();
    changes
        .iter()
        .filter(|(_, change)| change.amount.sign() == Sign::Plus)
        .map(|(to, change)| {
            let senders = changes.iter().filter(|(_, sender)| sender.asset_id == change.asset_id && sender.amount.sign() == Sign::Minus).collect::<Vec<_>>();
            let [(from, _)] = senders[..] else {
                return None;
            };
            Some(TransactionAssetTransfer {
                asset_id: change.asset_id.clone(),
                from: from.to_string(),
                to: to.to_string(),
                value: change.amount.magnitude().clone(),
            })
        })
        .collect()
}

fn map_stake_action(transaction: &BlockTransaction, slot: u64) -> Option<StakeAction> {
    let mut actions = Vec::new();
    for instruction in &transaction.transaction.message.instructions {
        match transaction.instruction_program(instruction)? {
            COMPUTE_BUDGET_PROGRAM_ID | MEMO_PROGRAM_ID | SYSTEM_PROGRAM_ID => {}
            STAKE_PROGRAM_ID => {
                let data = decode_base58(&instruction.data).ok()?;
                let stake_account = usize::from(*instruction.accounts.first()?);
                let pre_balance = *transaction.meta.pre_balances.get(stake_account)?;
                let post_balance = *transaction.meta.post_balances.get(stake_account)?;
                let action = match *data.first_chunk::<4>()? {
                    stake::INITIALIZE_DISCRIMINANT => continue,
                    stake::DELEGATE_STAKE_DISCRIMINANT => StakeAction {
                        transaction_type: TransactionType::StakeDelegate,
                        from: transaction.instruction_signer(instruction, 5)?.clone(),
                        to: transaction.instruction_account(instruction, 1)?.clone(),
                        value: BigUint::from(post_balance.saturating_sub(rent_exempt_minimum_at_slot(STAKE_ACCOUNT_SPACE, slot))),
                    },
                    stake::DEACTIVATE_DISCRIMINANT => StakeAction {
                        transaction_type: TransactionType::StakeUndelegate,
                        from: transaction.instruction_signer(instruction, 2)?.clone(),
                        to: transaction.instruction_account(instruction, 0)?.clone(),
                        value: BigUint::from(post_balance),
                    },
                    stake::WITHDRAW_DISCRIMINANT => StakeAction {
                        transaction_type: TransactionType::StakeWithdraw,
                        from: transaction.instruction_signer(instruction, 4)?.clone(),
                        to: transaction.instruction_account(instruction, 0)?.clone(),
                        value: BigUint::from(pre_balance.saturating_sub(post_balance)),
                    },
                    _ => return None,
                };
                actions.push(action);
            }
            _ => return None,
        }
    }
    let [action] = <[StakeAction; 1]>::try_from(actions).ok()?;
    Some(action)
}

fn map_metaplex_core_nft_transfer(transaction: &BlockTransaction, account_keys: &[String]) -> Option<MetaplexCoreNftTransfer> {
    if !account_keys.iter().any(|key| key == METAPLEX_CORE_PROGRAM) {
        return None;
    }
    let instruction = transaction
        .transaction
        .message
        .instructions
        .iter()
        .find(|instruction| transaction.instruction_program(instruction) == Some(METAPLEX_CORE_PROGRAM))?;
    let data = decode_base58(&instruction.data).ok()?;
    if data.first().copied() != Some(MPL_CORE_TRANSFER_V1) {
        return None;
    }
    let resolve = |position: usize| transaction.instruction_account(instruction, position).cloned();
    Some(MetaplexCoreNftTransfer {
        asset: resolve(0)?,
        collection: resolve(1)?,
        sender: transaction.instruction_signer(instruction, 2)?.clone(),
        new_owner: resolve(4)?,
    })
}

fn is_nft_token_transfer(transaction: &BlockTransaction, token_id: &str, value: &BigUint) -> bool {
    if value != &BigUint::from(1u8) {
        return false;
    }
    if !transaction
        .meta
        .pre_token_balances
        .iter()
        .chain(transaction.meta.post_token_balances.iter())
        .all(|balance| balance.ui_token_amount.decimals == 0)
    {
        return false;
    }

    transaction.transaction.message.instructions.iter().any(|instruction| {
        let Some(program) = transaction.instruction_program(instruction) else {
            return false;
        };
        let mint_account_index = if program == METAPLEX_PROGRAM {
            MPL_TOKEN_METADATA_MINT_ACCOUNT_INDEX
        } else if program == TOKEN_PROGRAM || program == TOKEN_PROGRAM_2022 {
            SPL_TRANSFER_CHECKED_MINT_ACCOUNT_INDEX
        } else {
            return false;
        };
        if transaction.instruction_account(instruction, mint_account_index).map(String::as_str) != Some(token_id) {
            return false;
        }
        let Ok(data) = decode_base58(&instruction.data) else {
            return false;
        };
        if program == METAPLEX_PROGRAM {
            data.first().copied() == Some(MPL_TOKEN_METADATA_TRANSFER_V1)
        } else {
            let [instruction, amount @ .., decimals] = data.as_slice() else {
                return false;
            };
            if *instruction != SPL_TRANSFER_CHECKED || *decimals != 0 {
                return false;
            }
            let Ok(amount) = <[u8; 8]>::try_from(amount) else {
                return false;
            };
            u64::from_le_bytes(amount) == 1
        }
    })
}

fn get_swap_provider(account_keys: &[String]) -> Option<(SwapProvider, &'static str)> {
    SWAP_PROGRAMS.iter().copied().find(|(_, program_id)| account_keys.iter().any(|key| key == program_id))
}

fn map_swap_metadata(transaction: &BlockTransaction, owner: &str, provider: SwapProvider) -> Option<TransactionSwapMetadata> {
    let native_change = transaction.get_balance_changes_by_owner(owner);
    let balance_changes = TokenBalanceChange {
        amount: native_change.amount + transaction.get_created_token_accounts_rent_by_owner(owner),
        ..native_change
    };
    let token_balance_changes = transaction.meta.get_token_balance_changes_by_owner(owner);

    let (from_asset, from_value, to_asset, to_value) = match token_balance_changes.as_slice() {
        [change] => {
            let (from, to) = match change.amount.sign() {
                Sign::Plus => (&balance_changes, change),
                Sign::Minus => (change, &balance_changes),
                Sign::NoSign => return None,
            };
            if to.amount.sign() != Sign::Plus || from.amount.sign() != Sign::Minus {
                return None;
            }
            (from.asset_id.clone(), from.amount.magnitude().clone(), to.asset_id.clone(), to.amount.magnitude().clone())
        }
        [a, b] => {
            let (from, to) = match a.amount.sign() {
                Sign::Plus => (b, a),
                Sign::Minus => (a, b),
                Sign::NoSign => return None,
            };
            (from.asset_id.clone(), from.amount.magnitude().clone(), to.asset_id.clone(), to.amount.magnitude().clone())
        }
        _ => return None,
    };

    Some(TransactionSwapMetadata::new(from_asset, from_value, to_asset, to_value, provider).with_referral_fee(map_referral_fee(transaction, owner)))
}

fn map_referral_fee(transaction: &BlockTransaction, owner: &str) -> Option<TransactionSwapReferralFee> {
    if owner == SOLANA_REFERRAL_ADDRESS {
        return None;
    }
    let token_changes = transaction.meta.get_token_balance_changes_by_owner(SOLANA_REFERRAL_ADDRESS);
    let native_change = transaction.get_balance_changes_by_owner(SOLANA_REFERRAL_ADDRESS);
    token_changes.into_iter().chain([native_change]).find(|change| change.amount.sign() == Sign::Plus).map(|change| TransactionSwapReferralFee {
        asset_id: match change.asset_id.token_id.as_deref() {
            Some(WSOL_TOKEN_ADDRESS) => CHAIN.as_asset_id(),
            _ => change.asset_id,
        },
        value: change.amount.magnitude().clone(),
    })
}

pub fn map_transaction_requests(signatures: Vec<TransactionSignature>) -> TransactionsResult {
    TransactionsResult::TransactionRequests(signatures.into_iter().map(|signature| TransactionIdRequest::new(CHAIN, signature.signature, None)).collect())
}

pub fn map_block_transactions(transactions: &BlockTransactions, slot: u64) -> Vec<primitives::Transaction> {
    transactions.transactions.iter().filter_map(|transaction| map_transaction(transaction, transactions.block_time, slot)).collect()
}

pub fn map_single_transaction(transaction: SingleTransaction) -> Option<primitives::Transaction> {
    let block_transaction = BlockTransaction {
        meta: transaction.meta,
        transaction: transaction.transaction,
    };
    map_transaction(&block_transaction, transaction.block_time, transaction.slot)
}

pub fn map_transaction(transaction: &BlockTransaction, created_at: DateTime, slot: u64) -> Option<primitives::Transaction> {
    if transaction.transaction.signatures.len() > 2 {
        return None;
    }

    let chain = CHAIN;
    let account_keys = &transaction.transaction.message.account_keys;
    let hash = transaction.transaction.signatures.first()?.clone();
    let fee = transaction.meta.fee;
    let state = if transaction.meta.has_error() { TransactionState::Reverted } else { TransactionState::Confirmed };
    let fee_asset_id = chain.as_asset_id();
    let memo = map_memo(transaction);

    if let Some(transaction) = ProtocolParsers::map_transaction(transaction, created_at, memo.as_deref()) {
        return Some(transaction);
    }

    if let Some(asset_transfers) = map_native_transfers(transaction).or_else(|| map_token_transfers(transaction))
        && let Some((transfer, metadata)) = TransactionAssetTransfersMetadata::first_with_metadata(asset_transfers)
    {
        let (transaction_type, asset_id, metadata) = match transfer.asset_id.token_id.as_deref() {
            Some(token_id) if metadata.is_none() && is_nft_token_transfer(transaction, token_id, &transfer.value) => {
                let metadata = TransactionNFTTransferMetadata::from_asset_id(NFTAssetId::new(chain, token_id, token_id));
                (TransactionType::TransferNFT, chain.as_asset_id(), serde_json::to_value(metadata).ok())
            }
            _ => (TransactionType::Transfer, transfer.asset_id, metadata),
        };
        return Some(Transaction::new(
            hash,
            asset_id,
            transfer.from,
            transfer.to,
            None,
            transaction_type,
            state,
            BigUint::from(fee),
            fee_asset_id,
            transfer.value,
            memo,
            metadata,
            created_at,
        ));
    }

    if let Some(action) = map_stake_action(transaction, slot) {
        return Some(Transaction::new(
            hash,
            chain.as_asset_id(),
            action.from,
            action.to,
            None,
            action.transaction_type,
            state,
            BigUint::from(fee),
            fee_asset_id,
            action.value,
            memo,
            None,
            created_at,
        ));
    }

    if let Some(nft) = map_metaplex_core_nft_transfer(transaction, account_keys) {
        let metadata = TransactionNFTTransferMetadata::from_asset_id(NFTAssetId::new(chain, &nft.collection, &nft.asset));
        return Some(Transaction::new(
            hash,
            chain.as_asset_id(),
            nft.sender,
            nft.new_owner,
            None,
            TransactionType::TransferNFT,
            state,
            BigUint::from(fee),
            fee_asset_id,
            BigUint::from(0u32),
            memo,
            serde_json::to_value(metadata).ok(),
            created_at,
        ));
    }

    let sender = account_keys.first()?.clone();
    if let Some((provider, program_id)) = get_swap_provider(account_keys)
        && let Some(swap) = map_swap_metadata(transaction, &sender, provider)
    {
        let transaction = Transaction::new(
            hash,
            swap.from_asset.clone(),
            sender.clone(),
            sender,
            Some(program_id.to_string()),
            TransactionType::Swap,
            state,
            BigUint::from(fee),
            chain.as_asset_id(),
            swap.from_value.clone(),
            memo,
            serde_json::to_value(swap).ok(),
            created_at,
        );
        return Some(transaction);
    }

    let contract = transaction
        .transaction
        .message
        .instructions
        .iter()
        .filter_map(|instruction| transaction.instruction_program(instruction))
        .find(|program| !SYSTEM_PROGRAMS.contains(program))?;
    let value = transaction.get_balance_change(&sender);

    Some(Transaction::new(
        hash,
        chain.as_asset_id(),
        sender.clone(),
        sender,
        Some(contract.to_string()),
        TransactionType::SmartContractCall,
        state,
        BigUint::from(fee),
        fee_asset_id,
        BigUint::from(value),
        memo,
        None,
        created_at,
    ))
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::instructions::token::SET_AUTHORITY_DISCRIMINANT;
    use crate::provider::testkit::TEST_TRANSACTION_ID;
    use crate::{PYUSD_TOKEN_MINT, RELAY_DEPOSITORY_PROGRAM_ID, USDC_TOKEN_MINT, USDT_TOKEN_MINT};
    use gem_encoding::encode_base58;
    use primitives::{JsonRpcResult, TransactionDirection, asset_constants::SOLANA_USDC_ASSET_ID, testkit::json::load_json_rpc_result, testkit::signer_mock::TEST_SOLANA_SENDER};

    const SPL_NFT_MINT: &str = "4umMdShNxbdnoV2EZjUp6h5GYYneZFLH9otBEU2K3ZYP";
    const PNFT_MINT: &str = "HP82kPNXnQcozjDrV4dLYfV6wwABQDMVPJXezDbZXHEy";
    const CORE_ASSET: &str = "JATWmjADckr2M7TX5xMfo1HNfYS66DKot15fJ4hVLrVE";
    const CORE_COLLECTION: &str = "5pQfZttNUtaj8sySRY9RsdtB81aEAQDh2vnacpxiwTpT";

    #[test]
    fn test_map_mayan_deposit_without_local_swap_output() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/mayan_deposit_jupiter_route.json"))).unwrap();

        assert_eq!(transaction.hash(), "vXUaBxa3MtnodHE7by5sXpExWHoMdcp7qiMKk1UoM8CnYBGD84KpzbErWLVf7RfjAmsrhJxjJ3Df7hqJ4Qh4umb");
        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.state, TransactionState::Confirmed);
    }

    #[test]
    fn test_map_orca_swap_referral_fee() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/swap_orca_referral_fee.json"))).unwrap();
        let metadata = transaction.swap_metadata().unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(metadata.provider.as_deref(), Some("orca"));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionSwapReferralFee {
                asset_id: AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                value: BigUint::from(6000u32),
            })
        );
    }

    #[test]
    fn test_map_orca_swap_native_output_referral_fee() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/swap_orca_native_referral_fee.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(
            transaction.swap_metadata(),
            Some(TransactionSwapMetadata {
                from_asset: AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                from_value: BigUint::from(1_000_000u32),
                to_asset: AssetId::from_chain(Chain::Solana),
                to_value: BigUint::from(9_391_724u32),
                provider: Some("orca".to_string()),
                referral_fee: Some(TransactionSwapReferralFee {
                    asset_id: AssetId::from_chain(Chain::Solana),
                    value: BigUint::from(47_196u32),
                }),
            })
        );
    }

    #[test]
    fn test_map_raydium_swap_native_output_referral_fee() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/swap_raydium_native_referral_fee.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(
            transaction.swap_metadata(),
            Some(TransactionSwapMetadata {
                from_asset: AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                from_value: BigUint::from(1_000_000u32),
                to_asset: AssetId::from_chain(Chain::Solana),
                to_value: BigUint::from(9_530_731u32),
                provider: Some("raydium_clmm".to_string()),
                referral_fee: Some(TransactionSwapReferralFee {
                    asset_id: AssetId::from_chain(Chain::Solana),
                    value: BigUint::from(47_893u32),
                }),
            })
        );
    }

    #[test]
    fn test_map_orca_swap_native_input_referral_fee() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/swap_orca_native_input_referral_fee.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(
            transaction.swap_metadata(),
            Some(TransactionSwapMetadata {
                from_asset: AssetId::from_chain(Chain::Solana),
                from_value: BigUint::from(10_000_000u32),
                to_asset: AssetId::from_token(Chain::Solana, USDC_TOKEN_MINT),
                to_value: BigUint::from(1_053_552u32),
                provider: Some("orca".to_string()),
                referral_fee: Some(TransactionSwapReferralFee {
                    asset_id: AssetId::from_chain(Chain::Solana),
                    value: BigUint::from(50_000u32),
                }),
            })
        );
    }

    #[test]
    fn test_map_transfer_sol_with_memo_and_compute_budget() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/transfer_sol_with_memo_compute.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.from, "BUW2vSJMbNojvi9vh1oRg6Qd88GAYSqZifXzZ7JN8uKV");
        assert_eq!(transaction.to, "7YjizA4PUnLvuKijmEHjdDDbfWyG2LMqGCLVjpWrARCA");
        assert!(transaction.memo.as_deref().is_some_and(|memo| memo.starts_with('=')));
    }

    #[test]
    fn test_transaction_relay_token_deposit_lookup_table() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/relay_deposit_token_lookup_table.json"))).unwrap();
        let expected = Transaction::new(
            "4JYHmWNmuCXuTMfNFWVYLWsoJSfbaukdzYLDQ12Cxj6A8DsChLwRuUHWKe33JqNtKGM7wPHckz3EvGvvaLE8ormn".to_string(),
            SOLANA_USDC_ASSET_ID.clone(),
            "B1nzrk99FEDAYB2M82yepdvEv1YBRJKcx5Y5R6MSDW1Q".to_string(),
            RELAY_DEPOSITORY_PROGRAM_ID.to_string(),
            Some(RELAY_DEPOSITORY_PROGRAM_ID.to_string()),
            TransactionType::Swap,
            TransactionState::Confirmed,
            BigUint::from(5000u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(5_000_000u64),
            None,
            None,
            DateTime::from_timestamp(1789191680),
        )
        .with_data(Some("0x0b9c60da27a3b413404b4c0000000000c6a8c2d31b9e05f9f719c821dff2de43bc811d4efabd39565a355977c7143370".to_string()));

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_nft_spl_token_transfer() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/nft_spl_token_transfer.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);
        assert_eq!(transaction.asset_id, Chain::Solana.as_asset_id());
        assert_eq!(transaction.from, "2k5AXX4guW9XwRQ1AKCpAuUqgWDpQpwFfpVFh3hnm2Ha");
        assert_eq!(transaction.to, "2xSHLfiPs3aEhzbLnYbyzWYMEaYnwSwJwAnVh5CwHWwX");
        assert_eq!(transaction.value, BigUint::from(1u64));
        assert_eq!(transaction.fee, BigUint::from(10000u64));
        assert_eq!(transaction.created_at, DateTime::from_timestamp(1687444563));

        let metadata: TransactionNFTTransferMetadata = serde_json::from_value(transaction.metadata.unwrap()).unwrap();
        assert_eq!(metadata.asset_id, NFTAssetId::new(Chain::Solana, SPL_NFT_MINT, SPL_NFT_MINT));
    }

    #[test]
    fn test_transaction_nft_token_metadata_transfer() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/nft_token_program_transfer.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);
        assert_eq!(transaction.asset_id, Chain::Solana.as_asset_id());
        assert_eq!(transaction.from, "8wytzyCBXco7yqgrLDiecpEt452MSuNWRe7xsLgAAX1H");
        assert_eq!(transaction.to, "FGbkx8rYTPJubjyScReeps6GA83D1nSmFr3BrN7buokb");
        assert_eq!(transaction.value, BigUint::from(1u64));
        assert_eq!(transaction.fee, BigUint::from(7500u64));
        assert_eq!(transaction.created_at, DateTime::from_timestamp(1779221552));

        let metadata: TransactionNFTTransferMetadata = serde_json::from_value(transaction.metadata.unwrap()).unwrap();
        assert_eq!(metadata.asset_id, NFTAssetId::new(Chain::Solana, PNFT_MINT, PNFT_MINT));
    }

    #[test]
    fn test_transaction_nft_mplcore_transfer() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/nft_mplcore_transfer.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);
        assert_eq!(transaction.asset_id, Chain::Solana.as_asset_id());
        assert_eq!(transaction.from, "8wytzyCBXco7yqgrLDiecpEt452MSuNWRe7xsLgAAX1H");
        assert_eq!(transaction.to, "G7B17AigRCGvwnxFc5U8zY5T3NBGduLzT7KYApNU2VdR");
        assert_eq!(transaction.value, BigUint::from(0u64));
        assert_eq!(transaction.fee, BigUint::from(79998u64));
        assert_eq!(transaction.created_at, DateTime::from_timestamp(1752111467));

        let metadata: TransactionNFTTransferMetadata = serde_json::from_value(transaction.metadata.unwrap()).unwrap();
        assert_eq!(metadata.asset_id, NFTAssetId::new(Chain::Solana, CORE_COLLECTION, CORE_ASSET));
    }

    #[test]
    fn test_transaction_nft_mplcore_transfer_from_unsigned_sender() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/nft_mplcore_transfer_unsigned_sender.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(transaction.from, "DScDQ1zV4qVMU8HQmfcJkjZhfo5QqCWdV7dbxkb2gU9C");
        assert_eq!(transaction.state, TransactionState::Reverted);
    }

    #[test]
    fn test_transaction_swap_token_to_sol() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/swap_token_to_sol.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1), 0).unwrap();
        let expected = TransactionSwapMetadata::new(
            AssetId::from_token(Chain::Solana, "BKpSnSdNdANUxKPsn4AQ8mf4b9BoeVs9JD1Q8cVkpump"),
            BigUint::from(393647577456u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(140927839u64),
            SwapProvider::Jupiter,
        );

        assert_eq!(transaction.metadata, Some(serde_json::to_value(expected).unwrap()));
    }

    #[test]
    fn test_transaction_swap_token_to_token() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/swap_token_to_token.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1), 0).unwrap();
        let expected = TransactionSwapMetadata::new(
            AssetId::from_token(Chain::Solana, PYUSD_TOKEN_MINT),
            BigUint::from(1000000u64),
            AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
            BigUint::from(999932u64),
            SwapProvider::Jupiter,
        );

        assert_eq!(transaction.metadata, Some(serde_json::to_value(expected).unwrap()));
    }

    #[test]
    fn test_transaction_swap_sol_to_token() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/swap_sol_to_token.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1), 0).unwrap();
        let expected = TransactionSwapMetadata {
            referral_fee: Some(TransactionSwapReferralFee {
                asset_id: AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                value: BigUint::from(8436u64),
            }),
            ..TransactionSwapMetadata::new(
                Chain::Solana.as_asset_id(),
                BigUint::from(10000000u64),
                AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                BigUint::from(1678930u64),
                SwapProvider::Jupiter,
            )
        };

        assert_eq!(transaction.metadata, Some(serde_json::to_value(expected).unwrap()));
    }

    #[test]
    fn test_transaction_swap_jupiter_referral_fee() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/swap_jupiter_referral_fee.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1), 0).unwrap();
        let metadata = transaction.swap_metadata().unwrap();

        assert_eq!(metadata.from_asset, AssetId::from_token(Chain::Solana, "LinkhB3afbBKb2EQQu7s7umdZceV3wcvAUJhQAfQ23L"));
        assert_eq!(metadata.from_value, BigUint::from(3000000000u64));
        assert_eq!(metadata.to_asset, SOLANA_USDC_ASSET_ID.clone());
        assert_eq!(metadata.to_value, BigUint::from(44913642u64));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionSwapReferralFee {
                asset_id: SOLANA_USDC_ASSET_ID.clone(),
                value: BigUint::from(225696u64),
            })
        );
    }

    #[test]
    fn test_transaction_swap_jupiter_new_token_account_rent() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/swap_jupiter_new_token_account_rent.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1), 0).unwrap();
        let metadata = transaction.swap_metadata().unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(metadata.from_asset, AssetId::from_token(Chain::Solana, "CASHx9KJUStyftLFWGvEVf59SGeG9sh5FfcnZMVPCASH"));
        assert_eq!(metadata.from_value, BigUint::from(100000u64));
        assert_eq!(metadata.to_asset, Chain::Solana.as_asset_id());
        assert_eq!(metadata.to_value, BigUint::from(837080u64));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionSwapReferralFee {
                asset_id: Chain::Solana.as_asset_id(),
                value: BigUint::from(4206u64),
            })
        );
    }

    #[test]
    fn test_transaction_swap_okx_token_to_token() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/swap_okx_token_to_token.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1), 0).unwrap();
        let expected = TransactionSwapMetadata {
            referral_fee: Some(TransactionSwapReferralFee {
                asset_id: SOLANA_USDC_ASSET_ID.clone(),
                value: BigUint::from(280306u64),
            }),
            ..TransactionSwapMetadata::new(
                SOLANA_USDC_ASSET_ID.clone(),
                BigUint::from(56061275u64),
                AssetId::from_token(Chain::Solana, "HmMubgKx91Tpq3jmfcKQwsv5HrErqnCTTRJMB6afFR2u"),
                BigUint::from(2190151370200u64),
                SwapProvider::Okx,
            )
        };

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.asset_id, SOLANA_USDC_ASSET_ID.clone());
        assert_eq!(transaction.contract, Some(OKX_DEX_V2_PROGRAM_ID.to_string()));
        assert_eq!(transaction.value, BigUint::from(56061275u64));
        assert_eq!(transaction.metadata, Some(serde_json::to_value(expected).unwrap()));
    }

    #[test]
    fn test_transaction_transfer_sol() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/transfer_sol.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1751394455), 0).unwrap();
        let expected = Transaction::new(
            "t6DpS6U7G2UG4QwDq4mPM7F45Rnttxp2pHGRwTYsF7frxAs7KmSWWDcpMneMUULbKndkZy8iUvSU1AZUsqzDCPN".to_string(),
            Chain::Solana.as_asset_id(),
            "DyB4TbDBqPUsCfsJMuoqjktEAod7D3KMNULSo7R1Rb61".to_string(),
            "DfXygSm4jCyNCybVYYK6DwvWqjKee8pbDmJGcLWNDXjh".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(5000u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(2173u64),
            None,
            None,
            DateTime::from_timestamp(1751394455),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_transfer_sol_to_self() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/transfer_sol_to_self.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.from, "Ch4Hfd7yStCT1WzWKXpWFWgJzXfYRUzhK19E42MPM4b6");
        assert_eq!(transaction.to, "Ch4Hfd7yStCT1WzWKXpWFWgJzXfYRUzhK19E42MPM4b6");
        assert_eq!(transaction.value, BigUint::from(1_000_000u64));
        assert_eq!(transaction.fee, BigUint::from(6250u64));
    }

    #[test]
    fn test_transaction_transfer_sol_with_compute() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/transfer_sol_with_compute.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1750884182), 0).unwrap();
        let expected = Transaction::new(
            "2QeBm7G7qLmVTCVKAkbSUuZvcFjg6mBRVqaVSKWSZsTqJxHVTzMUwxDtu1Myfu8RzpUv5YMEBFFpGbwVM9ZQY8DL".to_string(),
            Chain::Solana.as_asset_id(),
            "8wytzyCBXco7yqgrLDiecpEt452MSuNWRe7xsLgAAX1H".to_string(),
            "7nVDzZUjrBA3gHs3gNcHidhmR96CH7KpKsU8pyBZGHUr".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(7500u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(69000000u64),
            None,
            None,
            DateTime::from_timestamp(1750884182),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_transfer_sol_compute_program_last() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/transfer_sol_compute_program_last.json"))).unwrap();
        let expected = Transaction::new(
            "55cdNy5LCuvW6SC3uZstkHwAt9Tpu3EMn1LujddzX93X6LNd2VaXsbvoUMkgdyuDJ8W6MGDrucVxMGqiipf596fv".to_string(),
            Chain::Solana.as_asset_id(),
            "ASTyfSima4LLAdDgoFGkgqoKowG1LZFDr9fAQrg7iaJZ".to_string(),
            "BEMoVoNd74UEaRsyKsqhQvwawtm3qDKMKWUZtwKWVT3d".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(8125u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(66825800u64),
            None,
            None,
            DateTime::from_timestamp(1786173123),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_transfer_sol_durable_nonce() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/transfer_sol_durable_nonce.json"))).unwrap();
        let expected = Transaction::new(
            "3QQuTBRaWbKMDRrLb1xy4VAwUsvbhqanSc38qQMjZo6JT34qs9GXmkJm6BWk4xAvVWADXAGdrnneQna9tFDXtaA4".to_string(),
            Chain::Solana.as_asset_id(),
            "5HQZd9ovzAF1TLnHRAq1zcSnXC9HAp3EwhoxMHvo8rxB".to_string(),
            "Bnm4JEZAgvk8FE8ex9da61Wv1WQyJbr71DZvwwdXyXa".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(10035u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(15_577_216_950u64),
            None,
            None,
            DateTime::from_timestamp(1795291836),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_map_transaction_batch_transfers() {
        let binance = "8DfHuYFv7VQ6wgcGtVDN2vtFn5ezF52hHNtPWYcqm8hU";
        let sol = Chain::Solana.as_asset_id();
        for (json, sender, asset_id, recipients) in [
            (
                include_str!("../../testdata/transfer_sol_batch.json"),
                binance,
                sol.clone(),
                vec![
                    ("AdBGzr5SDJWq2qUxe4NnA4YdYt3hph6vrdq6N5QqqwGi", 249_000_000u64),
                    ("8hKoBbMHpR2bMJXfXpFqByxE8GVdbqAfuWBQ8nUxELd6", 15_383_078_380),
                    ("C8FCr3fQM5AMK4T8pxywdRsKhsamFA7xC9cdQMeQ1zQ3", 143_267_720),
                ],
            ),
            (
                include_str!("../../testdata/transfer_sol_batch_fee_payer.json"),
                "A77HErqtfN1hLLpvZ9pCtu66FEtM8BveoaKbbMoZ4RiR",
                sol,
                vec![("F4r9X4FxJ7fEdQXEFyHxS9yaMJkksVmHubyxn2DhMEkr", 602_557_440), ("2nM7KXM1km1SxgvzQNkcVwq1eCapAetjVAQdFfE31TyN", 2_780_815_400)],
            ),
            (
                include_str!("../../testdata/transfer_token_batch.json"),
                binance,
                SOLANA_USDC_ASSET_ID.clone(),
                vec![("Pe8aGtSjeuVR6a48EWN7Zd7nkLeqbhSexFQqZ1YW5CM", 412_120_037), ("5p5L8nLgHHs7Dovj1SzJjZa2hTy2vgUBeVmY9gzLEFsg", 5_358_732_375)],
            ),
        ] {
            let transaction = map_single_transaction(load_json_rpc_result(json)).unwrap();

            assert_eq!(
                transaction.asset_transfers_metadata().unwrap().asset_transfers,
                recipients
                    .iter()
                    .map(|(to, value)| TransactionAssetTransfer {
                        asset_id: asset_id.clone(),
                        from: sender.to_string(),
                        to: to.to_string(),
                        value: BigUint::from(*value),
                    })
                    .collect::<Vec<_>>()
            );
            for (to, value) in recipients {
                let wallet = transaction.finalize(vec![to.to_string()]);
                assert_eq!(
                    (wallet.transaction_type, wallet.asset_id, wallet.to.as_str(), wallet.value, wallet.direction, wallet.metadata),
                    (TransactionType::Transfer, asset_id.clone(), to, BigUint::from(value), primitives::TransactionDirection::Incoming, None)
                );
            }
        }
    }

    #[test]
    fn test_transaction_transfer_sol_fee_payer() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/transfer_sol_fee_payer.json"))).unwrap();
        let expected = Transaction::new(
            "5a5jXE94xYxB85zSbSwxzsPfxx9w8fgCyb8HsFv6hykLkoq4tnjWuvp3iwQFbakLwFAzqoQr1SWLGgcqsbVBe6XT".to_string(),
            Chain::Solana.as_asset_id(),
            "B48kNVXs4YK4amkBCH2XokQiv1SeiVQGHDR17xDeKAAn".to_string(),
            "8LsfsSBxo81xKL37VYbCwWFrTw2hVnTEESq77qc6dMaW".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(250_000u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(99_979_200u64),
            None,
            None,
            DateTime::from_timestamp(1795387778),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_transfer_sol_from_unsigned_sender() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/transfer_sol_unsigned_sender.json")));

        assert!(transaction.is_none());
    }

    #[test]
    fn test_transaction_transfer_sol_reference_key() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/transfer_sol_reference_key.json"))).unwrap();
        let expected = Transaction::new(
            "4rfMPzroYf5KFvoPUGmHPsSQPAG117YivLSs7snwTHahyZzS87RFeV6kxevBsMWJUdVyjK8Lh14TK1fe1CP4fZuW".to_string(),
            Chain::Solana.as_asset_id(),
            "4dkNBGW4TSyUhZCQcTQ8ti3fzvvmbtkEZAQx4vHAKwLu".to_string(),
            "ADuUkR4vqLUMWXxW9gh6D6L8pMSawimctcNZ5pGwDcEt".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(5000u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(500_000u64),
            None,
            None,
            DateTime::from_timestamp(1795291875),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_error_maps_to_reverted() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/transaction_reverted_program_account_not_found.json")).unwrap();

        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1), 0).unwrap();

        assert_eq!(transaction.state, TransactionState::Reverted);
    }

    #[test]
    fn test_map_transaction_by_hash() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/usdc_transfer.json"))).unwrap();
        let expected = Transaction::new(
            TEST_TRANSACTION_ID.to_string(),
            SOLANA_USDC_ASSET_ID.clone(),
            "37BenMAXFJMo3GaXKb2XLsNQXmd6VbbdShZWnwDj9D6k".to_string(),
            "3UJQqKq8Xyx4aVRmHgEwpQZiW7toYRQCTy6Bgp1RdKnK".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(5500u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(100000u64),
            None,
            None,
            DateTime::from_timestamp(1753346616),
        );

        assert_eq!(transaction, expected);

        let mut owner_changed: SingleTransaction = load_json_rpc_result(include_str!("../../testdata/usdc_transfer.json"));
        let instructions = &mut owner_changed.transaction.message.instructions;
        let set_owner = Instruction {
            data: encode_base58([SET_AUTHORITY_DISCRIMINANT, 2, 1]),
            ..instructions.last().unwrap().clone()
        };
        instructions.push(set_owner);
        let sender_balance = owner_changed.meta.post_token_balances.iter_mut().find(|balance| balance.owner == expected.from).unwrap();
        sender_balance.owner = TEST_SOLANA_SENDER.to_string();
        let owner_changed = map_single_transaction(owner_changed).unwrap();

        assert_eq!(
            owner_changed.asset_transfers_metadata().unwrap().asset_transfers,
            [(expected.to.as_str(), 100000u64), (TEST_SOLANA_SENDER, 5839648)]
                .map(|(to, value)| TransactionAssetTransfer {
                    asset_id: SOLANA_USDC_ASSET_ID.clone(),
                    from: expected.from.clone(),
                    to: to.to_string(),
                    value: BigUint::from(value),
                })
                .to_vec()
        );
        assert_eq!(owner_changed.finalize(vec![TEST_SOLANA_SENDER.to_string()]).direction, TransactionDirection::Incoming);
    }

    #[test]
    fn test_map_single_transaction_token_transfers() {
        let caller = "68ZCuYyR1vQwmvDb77YFBumHTfCVNjt6p8C4UpniHwS3";
        for (json, expected) in [
            (
                include_str!("../../testdata/spl_token2022_burn_and_transfer.json"),
                Some((
                    TransactionType::Transfer,
                    AssetId::from_token(Chain::Solana, "8wgwVYMZarRJrhLhhefXTmRFeZ6FmDv8oGJ477WLpump"),
                    "B3Nbp8RhE8MSqWGt8jvLAsx9KyqgmQanUnizLAsu9FpD",
                    "EWX8dCxoytKR8C736ZzAuL3XRY11s65L4dwR5LANxasX",
                    502500000u64,
                    None,
                    TransactionState::Confirmed,
                )),
            ),
            (
                include_str!("../../testdata/spl_transfer_from_two_sender_accounts.json"),
                Some((
                    TransactionType::Transfer,
                    SOLANA_USDC_ASSET_ID.clone(),
                    "64fcNUtAAockLpMJZ1DudHCMHJhLRBmgrmGvbrwmQzQw",
                    "KfHbT5Jrr5SV3CDkQVCLiSNWyVv5DmuVaCzbAHrzMFQ",
                    129714,
                    None,
                    TransactionState::Confirmed,
                )),
            ),
            (
                include_str!("../../testdata/spl_dapp_call_no_token_change.json"),
                Some((
                    TransactionType::SmartContractCall,
                    Chain::Solana.as_asset_id(),
                    caller,
                    caller,
                    0,
                    Some("ARmavNtb6xs7SpH3geahw434fwTrVw5BSvJf36CAbWKB"),
                    TransactionState::Confirmed,
                )),
            ),
        ] {
            let transaction = map_single_transaction(load_json_rpc_result(json));

            assert_eq!(
                transaction.map(|transaction| (
                    transaction.transaction_type,
                    transaction.asset_id,
                    transaction.from,
                    transaction.to,
                    transaction.value,
                    transaction.contract,
                    transaction.state,
                    transaction.metadata
                )),
                expected.map(|(transaction_type, asset_id, from, to, value, contract, state)| (transaction_type, asset_id, from.to_string(), to.to_string(), BigUint::from(value), contract.map(str::to_string), state, None))
            );
        }

        let mut own_move: SingleTransaction = load_json_rpc_result(include_str!("../../testdata/usdc_transfer.json"));
        for balance in own_move.meta.post_token_balances.iter_mut() {
            balance.owner = "37BenMAXFJMo3GaXKb2XLsNQXmd6VbbdShZWnwDj9D6k".to_string();
        }

        assert_eq!(map_single_transaction(own_move), None);

        let failed = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/spl_failed_transfer_to_new_account.json"))).unwrap();
        let usdt = AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT);
        let sender = "3CJoxK7VaP1jPt6TJ1ECvKJaEB6gzwv8pvZBCwTE4sMd";
        let recipients = ["GP7hzvShUD3mhiRVWXZ7Ti56uc3BF1dvPGcMJebPgC6Q", "3WD87mnpTZtaNZYk2ZasN83iQYn7f5aEcH5M1kQrLCQv"];

        assert_eq!(
            (failed.transaction_type.clone(), failed.state.clone(), &failed.asset_id, failed.from.as_str(), failed.to.as_str(), &failed.value),
            (TransactionType::Transfer, TransactionState::Reverted, &usdt, sender, recipients[0], &BigUint::from(11002165696u64))
        );
        assert_eq!(
            failed.asset_transfers_metadata().unwrap().asset_transfers,
            recipients
                .map(|to| TransactionAssetTransfer {
                    asset_id: usdt.clone(),
                    from: sender.to_string(),
                    to: to.to_string(),
                    value: BigUint::from(11002165696u64),
                })
                .to_vec()
        );

        let mut not_signed: SingleTransaction = load_json_rpc_result(include_str!("../../testdata/spl_failed_transfer_to_new_account.json"));
        let meta = &mut not_signed.meta;
        for balance in meta.pre_token_balances.iter_mut().chain(&mut meta.post_token_balances).filter(|balance| balance.owner == sender) {
            balance.owner = TEST_SOLANA_SENDER.to_string();
        }

        assert_eq!(map_single_transaction(not_signed), None);
    }

    #[test]
    fn test_transaction_solana_pay_usdc_transfer() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/solana_pay_usdc_transfer.json"))).unwrap();
        let expected = Transaction::new(
            "4sk4xbQPfT4YAmKHFCAxfkFvkEfuJhjf4kWHsPCGFmJS5VDRRDP3LX6P2QAbAfJcwAtYoXTXKm1R6wtr6PC2taeU".to_string(),
            SOLANA_USDC_ASSET_ID.clone(),
            "2xLHHcLBbiTHT6QmyrW9ayjFxrbAUpH91nSZKEv8ZLST".to_string(),
            "2kT9W3q7oXg6aPvFTN6DdK3FDZEqUigw6fmNc16YwL5n".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(5000u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(19000000u64),
            Some("ck:262:operator:m:1787598390".to_string()),
            None,
            DateTime::from_timestamp(1787598395),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_transfer_usdc_fee_payer() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/usdc_transfer_fee_payer.json"))).unwrap();
        let expected = Transaction::new(
            "65MevEhHuXZzwQ8VftyQUmbgbs41bj2KMhf6zDM5hqsXN6jxsHYniHbi7MMWQ4kitcgfRdsuYe1s7zAqtzPYXZVG".to_string(),
            SOLANA_USDC_ASSET_ID.clone(),
            "5QtyKPHtWUf45bNb5buQ6UxpL2ekSJxBCK9g8xMCsc9U".to_string(),
            "B1nzrk99FEDAYB2M82yepdvEv1YBRJKcx5Y5R6MSDW1Q".to_string(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(10000u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(24737625u64),
            None,
            None,
            DateTime::from_timestamp(1774244726),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_chainflip_vault_swap() {
        let result: JsonRpcResult<BlockTransaction> = serde_json::from_str(include_str!("../../testdata/chainflip_vault_swap.json")).unwrap();
        let transaction = map_transaction(&result.result, DateTime::from_timestamp(1772283531), 0).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(transaction.from, "CabroWmzUzcqqGvprUoC7RnJznuwX6qf5W1tSSaomri7");
        assert_eq!(transaction.contract, Some("J88B7gmadHzTNGiy54c9Ms8BsEXNdB2fntFyhKpk3qoT".to_string()));
        assert_eq!(transaction.value, BigUint::from(152686560u64));
    }

    #[test]
    fn test_transaction_stake_delegate_after_rent_cut() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/stake_delegate_after_rent_cut.json"))).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::StakeDelegate);
        assert_eq!(transaction.value, BigUint::from(1_999_155_400u64));
    }

    #[test]
    fn test_transaction_stake_delegate() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/stake_delegate.json"))).unwrap();
        let expected = Transaction::new(
            "WUgysPaf8PqApdWpEfyBaQ6se4dvwWzMMteEVj9iA4zBPrxeP4Rpk96zP3qnhik7PmwoZkPbzsVm2FJ7Wfmnaoq".to_string(),
            Chain::Solana.as_asset_id(),
            "8wytzyCBXco7yqgrLDiecpEt452MSuNWRe7xsLgAAX1H".to_string(),
            "9QU2QSxhb24FUX3Tu2FpczXjpK3VYrvRudywSZaM29mF".to_string(),
            None,
            TransactionType::StakeDelegate,
            TransactionState::Confirmed,
            BigUint::from(5250u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(97_717_120u64),
            Some("Stake via Gem Wallet".to_string()),
            None,
            DateTime::from_timestamp(1754945566),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_stake_deactivate() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/stake_deactivate.json"))).unwrap();
        let expected = Transaction::new(
            "48sNzqLAvjbqVtgPbVSWBYcYfrN4KEd2rP3tXSsYfTPryjpinKX4V99wU67EB4ydJJmRWqnc3aSZc9RUbPYhbB9a".to_string(),
            Chain::Solana.as_asset_id(),
            "8wytzyCBXco7yqgrLDiecpEt452MSuNWRe7xsLgAAX1H".to_string(),
            "AMYzorwT5BH1kThunfzYDXuDcDcixUsaG93u8V5WNYy5".to_string(),
            None,
            TransactionType::StakeUndelegate,
            TransactionState::Confirmed,
            BigUint::from(5250u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(10_483_935u64),
            None,
            None,
            DateTime::from_timestamp(1754677138),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_stake_withdraw() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/stake_withdraw.json"))).unwrap();
        let expected = Transaction::new(
            "3w2VTwmfXfuvJqEWBGWQ5VjrEw3xHPof5ExcGDTGvELDqXntv1xrwdkt3EyhXfUSW8QLFHwjb6Q1k6kZ7UXaBrJp".to_string(),
            Chain::Solana.as_asset_id(),
            "8wytzyCBXco7yqgrLDiecpEt452MSuNWRe7xsLgAAX1H".to_string(),
            "AMYzorwT5BH1kThunfzYDXuDcDcixUsaG93u8V5WNYy5".to_string(),
            None,
            TransactionType::StakeWithdraw,
            TransactionState::Confirmed,
            BigUint::from(5000u64),
            Chain::Solana.as_asset_id(),
            BigUint::from(10_487_253u64),
            None,
            None,
            DateTime::from_timestamp(1755634638),
        );

        assert_eq!(transaction, expected);
    }

    #[test]
    fn test_transaction_stake_from_unsigned_authority() {
        let transaction = map_single_transaction(load_json_rpc_result(include_str!("../../testdata/stake_deactivate_unsigned_authority.json")));

        assert!(transaction.is_none());
    }
}
