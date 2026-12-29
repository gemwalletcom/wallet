use std::collections::BTreeSet;

use gem_encoding::{borsh::BorshDeserialize, decode_base58};
use num_bigint::{BigInt, BigUint, Sign};
use primitives::decode_hex_literal;
use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata, TransactionAssetValue};
use primitives::{AssetId, Chain, Transaction, TransactionState, TransactionType};

use crate::{
    MAYAN_CPI_PROXY_PROGRAM_ID, MAYAN_FAST_MCTP_PROGRAM_ID, MAYAN_MCTP_PROGRAM_ID, MAYAN_SWIFT_V2_PROGRAM_ID, SYSTEM_PROGRAM_ID, SYSTEM_PROGRAMS, TOKEN_PROGRAM, TOKEN_PROGRAM_2022, WSOL_TOKEN_ADDRESS, anchor,
    instructions::{
        swap::{MAYAN_FAST_MCTP_INIT_BRIDGE_LEDGER, MAYAN_FAST_MCTP_INIT_ORDER_LEDGER, MAYAN_MCTP_INIT_BRIDGE_LEDGER, MAYAN_MCTP_INIT_ORDER_LEDGER, MAYAN_SWIFT_INIT_ORDER},
        system, token,
    },
    models::{BlockTransaction, Instruction},
};

use super::{JupiterParser, ParseContext, ParseContextExt, TransactionParser, jupiter, mint_asset_id};

const TARGET_PROGRAM_ACCOUNT_INDEX: usize = 0;
const TRADER_ACCOUNT_INDEX: usize = 1;
const SETTLE_DISCRIMINATOR: [u8; 8] = decode_hex_literal("af2ab957908366d4");
const SETTLE_STATE_TOKEN_ACCOUNT_INDEX: usize = 1;
const SETTLE_PAYER_ACCOUNT_INDEX: usize = 2;
const SETTLE_MINT_ACCOUNT_INDEX: usize = 3;
const SETTLE_RECIPIENT_ACCOUNT_INDEX: usize = 4;
const SETTLE_RECIPIENT_TOKEN_ACCOUNT_INDEX: usize = 6;

const SWIFT_AMOUNT_OFFSET: usize = 8;
const LEDGER_AMOUNT_OFFSET: usize = 40;

const DEPOSITS: [DepositLayout; 5] = [
    DepositLayout::new(MAYAN_SWIFT_V2_PROGRAM_ID, MAYAN_SWIFT_INIT_ORDER, SWIFT_AMOUNT_OFFSET, 7),
    DepositLayout::new(MAYAN_MCTP_PROGRAM_ID, MAYAN_MCTP_INIT_BRIDGE_LEDGER, LEDGER_AMOUNT_OFFSET, 5),
    DepositLayout::new(MAYAN_MCTP_PROGRAM_ID, MAYAN_MCTP_INIT_ORDER_LEDGER, LEDGER_AMOUNT_OFFSET, 4),
    DepositLayout::new(MAYAN_FAST_MCTP_PROGRAM_ID, MAYAN_FAST_MCTP_INIT_BRIDGE_LEDGER, LEDGER_AMOUNT_OFFSET, 6),
    DepositLayout::new(MAYAN_FAST_MCTP_PROGRAM_ID, MAYAN_FAST_MCTP_INIT_ORDER_LEDGER, LEDGER_AMOUNT_OFFSET, 5),
];

struct DepositLayout {
    program_id: &'static str,
    instruction: &'static str,
    amount_offset: usize,
    mint_account_index: usize,
}

impl DepositLayout {
    const fn new(program_id: &'static str, instruction: &'static str, amount_offset: usize, mint_account_index: usize) -> Self {
        Self {
            program_id,
            instruction,
            amount_offset,
            mint_account_index,
        }
    }
}

pub(super) struct MayanParser;

impl TransactionParser<ParseContext<'_>, Transaction> for MayanParser {
    fn matches(&self, context: &ParseContext<'_>) -> bool {
        context.transaction.transaction.message.instructions.iter().any(|instruction| is_cross_chain_instruction(context.transaction, instruction))
    }

    fn parse(&self, context: &ParseContext<'_>) -> Option<Transaction> {
        let instructions = &context.transaction.transaction.message.instructions;
        let deposit = instructions.iter().find_map(|instruction| Some((instruction, deposit_layout(context.transaction, instruction)?)));
        let Some((instruction, layout)) = deposit else {
            return settle_payout(context);
        };
        let trader = context.transaction.instruction_signer(instruction, TRADER_ACCOUNT_INDEX)?.clone();
        let (asset_id, value) = if context.transaction.meta.has_error() {
            requested_input(context, instruction, layout)?
        } else {
            source_debit(context.transaction, instruction, &trader)?
        };

        context.make_swap_transaction(trader, MAYAN_CPI_PROXY_PROGRAM_ID, asset_id, value)
    }
}

fn is_cross_chain_instruction(transaction: &BlockTransaction, instruction: &Instruction) -> bool {
    match transaction.instruction_program(instruction) {
        Some(MAYAN_SWIFT_V2_PROGRAM_ID) => true,
        Some(MAYAN_CPI_PROXY_PROGRAM_ID) => transaction.instruction_account(instruction, TARGET_PROGRAM_ACCOUNT_INDEX).is_some_and(|target| !SYSTEM_PROGRAMS.contains(&target.as_str())),
        _ => false,
    }
}

fn is_settle(transaction: &BlockTransaction, instruction: &Instruction) -> bool {
    transaction.instruction_program(instruction) == Some(MAYAN_SWIFT_V2_PROGRAM_ID) && decode_base58(&instruction.data).is_ok_and(|data| data.starts_with(&SETTLE_DISCRIMINATOR))
}

fn settle_payout(context: &ParseContext<'_>) -> Option<Transaction> {
    let transaction = context.transaction;
    if transaction.meta.has_error() {
        return None;
    }
    let instructions = transaction.transaction.message.instructions.iter().enumerate();
    let transfers = instructions
        .filter(|(_, instruction)| is_settle(transaction, instruction))
        .map(|(index, settle)| settle_transfer(transaction, index, settle))
        .collect::<Option<_>>()?;
    let (transfer, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(transfers)?;

    Some(Transaction::new(
        transaction.transaction.signatures.first()?.clone(),
        transfer.asset.asset_id,
        transfer.from,
        transfer.to,
        None,
        TransactionType::Transfer,
        TransactionState::Confirmed,
        transaction.fee(),
        Chain::Solana.as_asset_id(),
        transfer.asset.value,
        context.metadata.memo.map(str::to_owned),
        metadata,
        context.created_at,
    ))
}

fn settle_transfer(transaction: &BlockTransaction, index: usize, settle: &Instruction) -> Option<TransactionAssetTransfer> {
    let account = |position: usize| settle.accounts.get(position).copied();
    let payer = transaction.instruction_signer(settle, SETTLE_PAYER_ACCOUNT_INDEX)?;
    let mint = transaction.instruction_account(settle, SETTLE_MINT_ACCOUNT_INDEX)?;
    let recipient = transaction.instruction_account(settle, SETTLE_RECIPIENT_ACCOUNT_INDEX)?;
    let inner = &transaction.meta.inner_instructions.as_ref()?.iter().find(|group| group.index == index)?.instructions;

    let (asset_id, value, credit) = if mint == WSOL_TOKEN_ADDRESS {
        let recipient_index = usize::from(account(SETTLE_RECIPIENT_ACCOUNT_INDEX)?);
        let value = inner_transfer_value(
            transaction,
            inner,
            &[SYSTEM_PROGRAM_ID],
            &[account(SETTLE_PAYER_ACCOUNT_INDEX)?, account(SETTLE_RECIPIENT_ACCOUNT_INDEX)?],
            system::transfer_lamports,
        )?;
        let credit = transaction.meta.post_balances.get(recipient_index)?.checked_sub(*transaction.meta.pre_balances.get(recipient_index)?)?;
        (Chain::Solana.as_asset_id(), value, BigInt::from(credit))
    } else {
        let asset_id = AssetId::from_token(Chain::Solana, mint);
        let accounts = [account(SETTLE_STATE_TOKEN_ACCOUNT_INDEX)?, account(SETTLE_MINT_ACCOUNT_INDEX)?, account(SETTLE_RECIPIENT_TOKEN_ACCOUNT_INDEX)?];
        let value = inner_transfer_value(transaction, inner, &[TOKEN_PROGRAM, TOKEN_PROGRAM_2022], &accounts, token::transfer_checked_amount)?;
        let credit = transaction.meta.get_token_balance_changes_by_owner(recipient).into_iter().find(|change| change.asset_id == asset_id)?.amount;
        (asset_id, value, credit)
    };

    (credit == BigInt::from(value)).then(|| TransactionAssetTransfer {
        asset: TransactionAssetValue::new(asset_id, value.into()),
        from: payer.clone(),
        to: recipient.clone(),
    })
}

fn inner_transfer_value(transaction: &BlockTransaction, inner: &[Instruction], programs: &[&str], accounts: &[u8], decode: fn(&[u8]) -> Option<u64>) -> Option<u64> {
    let transfer = inner
        .iter()
        .find(|instruction| transaction.instruction_program(instruction).is_some_and(|program| programs.contains(&program)) && instruction.accounts.starts_with(accounts))?;
    decode(&decode_base58(&transfer.data).ok()?)
}

fn deposit_layout(transaction: &BlockTransaction, instruction: &Instruction) -> Option<&'static DepositLayout> {
    if transaction.instruction_program(instruction) != Some(MAYAN_CPI_PROXY_PROGRAM_ID) {
        return None;
    }
    let target = transaction.instruction_account(instruction, TARGET_PROGRAM_ACCOUNT_INDEX)?;
    let data = decode_base58(&instruction.data).ok()?;
    DEPOSITS.iter().find(|layout| target == layout.program_id && data.starts_with(&anchor::global_discriminator(layout.instruction)))
}

fn requested_input(context: &ParseContext<'_>, instruction: &Instruction, layout: &DepositLayout) -> Option<(AssetId, BigUint)> {
    if JupiterParser.matches(context) {
        return jupiter::requested_input(context);
    }
    let mint = context.transaction.instruction_account(instruction, layout.mint_account_index)?;
    let data = decode_base58(&instruction.data).ok()?;
    let amount = u64::deserialize(&mut data.get(layout.amount_offset..)?).ok()?;
    Some((mint_asset_id(mint), BigUint::from(amount)))
}

fn source_debit(transaction: &BlockTransaction, instruction: &Instruction, trader: &str) -> Option<(AssetId, BigUint)> {
    let mut debits = transaction.meta.get_token_balance_changes_by_owner(trader).into_iter().filter(|change| change.amount.sign() == Sign::Minus);
    if let Some(debit) = debits.next() {
        return debits.next().is_none().then(|| (debit.asset_id, debit.amount.into_parts().1));
    }

    let native = transaction.get_balance_change_without_rent_by_owner(trader);
    let amount = native.amount + created_order_accounts_rent(transaction, instruction, trader);
    (amount.sign() == Sign::Minus).then(|| (native.asset_id, amount.into_parts().1))
}

fn created_order_accounts_rent(transaction: &BlockTransaction, instruction: &Instruction, trader: &str) -> BigInt {
    let meta = &transaction.meta;
    let accounts: BTreeSet<u8> = instruction.accounts.iter().copied().collect();
    accounts
        .into_iter()
        .filter(|account| meta.pre_balances.get(usize::from(*account)) == Some(&0))
        .filter_map(|account| {
            let balance = BigInt::from(*meta.post_balances.get(usize::from(account))?);
            match meta.get_post_token_balance(i64::from(account)) {
                Some(token) if token.owner == trader => None,
                Some(token) if token.mint == WSOL_TOKEN_ADDRESS => Some(balance - BigInt::from(token.get_amount())),
                _ => Some(balance),
            }
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;
    use primitives::{AssetId, Chain, DateTime, SwapProvider, TransactionId, TransactionState, TransactionSwapMetadata, TransactionType, asset_constants::SOLANA_USDC_ASSET_ID, testkit::json_rpc::load_json_rpc_result};

    use crate::{
        JUPITER_PROGRAM_ID, USDT_TOKEN_MINT,
        models::{InnerInstructions, SingleTransaction},
    };

    use super::*;
    use crate::provider::{parsers::ProtocolParsers, testkit::map_reverted_transaction};

    fn decode_transaction(payload: &str) -> (BlockTransaction, DateTime) {
        let transaction = load_json_rpc_result::<SingleTransaction>(payload);
        let created_at = transaction.block_time;
        let transaction = BlockTransaction {
            meta: transaction.meta,
            transaction: transaction.transaction,
        };
        (transaction, created_at)
    }

    fn parse_transaction(payload: &str) -> Transaction {
        let (transaction, created_at) = decode_transaction(payload);
        ProtocolParsers::map_transaction(&transaction, created_at, None).unwrap()
    }

    #[test]
    fn test_parse_settle_payout() {
        let (settle, created_at) = decode_transaction(include_str!("../../../testdata/mayan_swift_settle_sol.json"));
        let (token_settle, _) = decode_transaction(include_str!("../../../testdata/mayan_swift_settle_token.json"));
        let parse = |transaction: &BlockTransaction| ProtocolParsers::map_transaction(transaction, created_at, None);
        let payout = TransactionAssetTransfer {
            asset: TransactionAssetValue::new(Chain::Solana.as_asset_id(), BigUint::from(179_035_091u64)),
            from: "D8cJRpXaCWVK8c3doDq7Ymoz2XE4WyhFhbgNytWwqptA".to_string(),
            to: "9hL4w5EbRWmQyKSnuJtSfSHfY4v9WdoydGYX52T5MjDF".to_string(),
        };
        let native = Transaction::new(
            "sEuNxMUZDyhAqSXms9RbHMkcHVYUFj6ETi5FPMuDmiAEXXaPvvBUUkuvKiSV3AkSTfwMu5xM4uz6CwFiexeTpqB".to_string(),
            payout.asset.asset_id.clone(),
            payout.from.clone(),
            payout.to.clone(),
            None,
            TransactionType::Transfer,
            TransactionState::Confirmed,
            BigUint::from(5_000u64),
            Chain::Solana.as_asset_id(),
            payout.asset.value.clone(),
            None,
            None,
            created_at,
        );
        let token = Transaction {
            id: TransactionId::new(Chain::Solana, "546YesyvZ1X2T1sP2mTxSK73QpkYXtJAS1qdi65JN93TUDdt8CeamDTU5Jz1GH7iKMGVKpabxiwqx5JaMxVCdRzg".to_string()),
            asset_id: AssetId::from_token(Chain::Solana, "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB"),
            to: "A58atRa44FuEJQpYHJLCVDVLvkQTBmV4EFhkrbBkR3rd".to_string(),
            value: BigUint::from(59_919_504u64),
            ..native.clone()
        };

        let mut batched = settle.clone();
        let tip = batched.transaction.message.instructions[1].clone();
        let mut second_settle = batched.transaction.message.instructions[0].clone();
        second_settle.accounts[SETTLE_RECIPIENT_ACCOUNT_INDEX] = tip.accounts[1];
        batched.transaction.message.instructions.push(second_settle);
        batched.meta.inner_instructions.as_mut().unwrap().push(InnerInstructions { index: 2, instructions: vec![tip] });
        let second_payout = TransactionAssetTransfer {
            asset: TransactionAssetValue::new(payout.asset.asset_id.clone(), BigUint::from(50_000u64)),
            to: "DttWaMuVvTiduZRnguLF7jNxTgiMBZ1hyAumKUiL2KRL".to_string(),
            ..payout.clone()
        };
        let asset_transfers = TransactionAssetTransfersMetadata {
            asset_transfers: vec![payout, second_payout],
        };

        assert_eq!(parse(&settle), Some(native.clone()));
        assert_eq!(parse(&token_settle), Some(token));
        assert_eq!(
            parse(&batched),
            Some(Transaction {
                metadata: serde_json::to_value(asset_transfers).ok(),
                ..native
            })
        );

        let mut credited_more = settle.clone();
        credited_more.meta.post_balances[3] += 1;
        let mut other_instruction = settle.clone();
        other_instruction.meta.inner_instructions.as_mut().unwrap()[0].index = 1;
        let mut other_payer = settle.clone();
        other_payer.meta.inner_instructions.as_mut().unwrap()[0].instructions[1].accounts[0] = 1;
        let mut other_program = settle.clone();
        other_program.meta.inner_instructions.as_mut().unwrap()[0].instructions[1].program_id_index = 5;
        let mut other_discriminator = settle.clone();
        other_discriminator.transaction.message.instructions[0].data = settle.transaction.message.instructions[1].data.clone();
        let mut failed = settle.clone();
        failed.meta.err = Some(serde_json::Value::Null);
        let mut payer_not_signed = token_settle.clone();
        payer_not_signed.transaction.message.instructions[0].accounts[SETTLE_PAYER_ACCOUNT_INDEX] = 1;
        let mut other_token_account = token_settle;
        other_token_account.meta.inner_instructions.as_mut().unwrap()[0].instructions[0].accounts[2] = 3;

        for rejected in [credited_more, other_instruction, other_payer, other_program, other_discriminator, failed, payer_not_signed, other_token_account] {
            assert_eq!(parse(&rejected), None);
        }
    }

    #[test]
    fn test_parse_token_deposit() {
        let transaction = parse_transaction(include_str!("../../../testdata/mayan_swift_deposit_token.json"));

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.asset_id, AssetId::from_token(Chain::Solana, "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB"));
        assert_eq!(transaction.from, "AVuw5YptnLN5KJM2L52CbGYu4nzjiDYrCF1XZ4E9oTun");
        assert_eq!(transaction.to, MAYAN_CPI_PROXY_PROGRAM_ID);
        assert_eq!(transaction.contract.as_deref(), Some(MAYAN_CPI_PROXY_PROGRAM_ID));
        assert_eq!(transaction.value, BigUint::from(1_000_000_000u64));
        assert!(transaction.metadata.is_none());
    }

    #[test]
    fn test_parse_routed_native_deposit() {
        let transaction = parse_transaction(include_str!("../../../testdata/mayan_deposit_jupiter_route.json"));

        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.asset_id, Chain::Solana.as_asset_id());
        assert_eq!(transaction.from, "BnPkG7QaDZQ4k4m2sPYb5mVEA2GgpphY9kgzWAHxjtvC");
        assert_eq!(transaction.to, MAYAN_CPI_PROXY_PROGRAM_ID);
        assert_eq!(transaction.value, BigUint::from(10_000_000u64));
    }

    #[test]
    fn test_parse_mctp_deposit() {
        for (payload, trader, value) in [
            (include_str!("../../../testdata/mayan_mctp_order.json"), "2KJa5CnskVXMJ7XJrSMt3uhmYxY47n1WBB2nxXaxTQjd", 20_000_000u64),
            (include_str!("../../../testdata/mayan_fast_mctp_order.json"), "FqyL3KzNfNYP2xoxSPN5hpiSG1THBhsnM9PsV8T8yGyj", 15_000_000),
        ] {
            let swap = parse_transaction(payload);

            assert_eq!((swap.transaction_type.clone(), swap.state), (TransactionType::Swap, TransactionState::Confirmed));
            assert_eq!((swap.asset_id.clone(), swap.value.clone()), (Chain::Solana.as_asset_id(), BigUint::from(value)));
            assert_eq!((swap.from.as_str(), swap.to.as_str()), (trader, MAYAN_CPI_PROXY_PROGRAM_ID));
            assert!(swap.metadata.is_none());

            let reverted = Transaction {
                state: TransactionState::Reverted,
                ..swap
            };
            assert_eq!(map_reverted_transaction(load_json_rpc_result(payload)), Some(reverted));
        }
    }

    #[test]
    fn test_parse_reverted_deposit() {
        let transaction = parse_transaction(include_str!("../../../testdata/mayan_deposit_jupiter_route_reverted.json"));

        assert_eq!((transaction.transaction_type.clone(), transaction.state), (TransactionType::Swap, TransactionState::Reverted));
        assert_eq!((transaction.asset_id.clone(), transaction.value.clone()), (Chain::Solana.as_asset_id(), BigUint::from(311_060_459u64)));
        assert_eq!((transaction.from.as_str(), transaction.to.as_str()), ("HfsK7u7P97KNu9uqYcdBnP646VuxiWhCMUCqc4wSX8tj", MAYAN_CPI_PROXY_PROGRAM_ID));
        assert!(transaction.metadata.is_none());

        for payload in [include_str!("../../../testdata/mayan_deposit_jupiter_route.json"), include_str!("../../../testdata/mayan_swift_deposit_token.json")] {
            let expected = Transaction {
                state: TransactionState::Reverted,
                ..parse_transaction(payload)
            };
            assert_eq!(map_reverted_transaction(load_json_rpc_result(payload)), Some(expected));
        }
    }

    #[test]
    fn test_parse_reverted_same_chain_swap() {
        let (cross_chain, created_at) = decode_transaction(include_str!("../../../testdata/mayan_deposit_jupiter_route_reverted.json"));
        let deposit = cross_chain.transaction.message.instructions.iter().position(|instruction| deposit_layout(&cross_chain, instruction).is_some()).unwrap();
        let mut same_chain = cross_chain.clone();
        same_chain.transaction.message.instructions.remove(deposit);
        let mut other_program = cross_chain;
        let accounts = &mut other_program.transaction.message.instructions[deposit].accounts;
        accounts[TARGET_PROGRAM_ACCOUNT_INDEX] = accounts[TRADER_ACCOUNT_INDEX];

        let swap = ProtocolParsers::map_transaction(&same_chain, created_at, None).unwrap();

        assert_eq!(
            (swap.transaction_type.clone(), swap.state, swap.contract.as_deref()),
            (TransactionType::Swap, TransactionState::Reverted, Some(JUPITER_PROGRAM_ID))
        );
        assert_eq!(
            swap.swap_metadata(),
            Some(TransactionSwapMetadata::new(
                Chain::Solana.as_asset_id(),
                BigUint::from(311_060_459u64),
                AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT),
                BigUint::from(18_544_755u64),
                SwapProvider::Jupiter,
            ))
        );
        assert_eq!(ProtocolParsers::map_transaction(&other_program, created_at, None), None);
    }

    #[test]
    fn test_parse_reverted_mctp_deposit() {
        let sol = Chain::Solana.as_asset_id();
        let usdt = AssetId::from_token(Chain::Solana, USDT_TOKEN_MINT);
        let usdc = SOLANA_USDC_ASSET_ID.clone();

        for (payload, requested, deposited) in [
            (include_str!("../../../testdata/mayan_mctp_bridge_reverted.json"), (usdt, 4_094_149_414u64), 4_069_690_110u64),
            (include_str!("../../../testdata/mayan_mctp_order_reverted.json"), (sol.clone(), 440_168_072), 32_227_950),
            (include_str!("../../../testdata/mayan_fast_mctp_bridge_reverted.json"), (usdc.clone(), 189_281_301_659), 189_281_301_659),
            (include_str!("../../../testdata/mayan_fast_mctp_order_reverted.json"), (sol, 2_000_015_490), 119_515_138),
        ] {
            let (routed, created_at) = decode_transaction(payload);
            let mut direct = routed.clone();
            direct.transaction.message.instructions.retain(|instruction| routed.instruction_program(instruction) != Some(JUPITER_PROGRAM_ID));

            for (transaction, (asset_id, value)) in [(&routed, requested), (&direct, (usdc.clone(), deposited))] {
                let swap = ProtocolParsers::map_transaction(transaction, created_at, None).unwrap();

                assert_eq!((swap.transaction_type, swap.state), (TransactionType::Swap, TransactionState::Reverted));
                assert_eq!((&swap.from, swap.to.as_str()), (&routed.transaction.message.account_keys[0], MAYAN_CPI_PROXY_PROGRAM_ID));
                assert!(swap.metadata.is_none());
                assert_eq!((swap.asset_id, swap.value), (asset_id, BigUint::from(value)));
            }
        }
    }
}
