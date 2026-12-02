use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{DateTime, Transaction, TransactionState, TransactionType, chain::Chain};

use crate::constants::{TRANSACTION_TYPE_TRANSFER_ALL, TRANSACTION_TYPE_TRANSFER_ALLOW_DEATH, TRANSACTION_TYPE_TRANSFER_KEEP_ALIVE};
use crate::models::rpc::{Block, Extrinsic, ExtrinsicArguments, ExtrinsicEvent, ExtrinsicTransfer};

pub fn map_transactions(chain: Chain, block: Block) -> Vec<Transaction> {
    let created_at = block.extrinsics.iter().find_map(|ext| match &ext.args {
        ExtrinsicArguments::Timestamp(timestamp) => Some(timestamp.now),
        _ => None,
    });

    let Some(created_at) = created_at else {
        return vec![];
    };

    block.extrinsics.into_iter().filter_map(|x| map_transaction(chain, x, created_at)).collect()
}

pub fn map_transaction(chain: Chain, transaction: Extrinsic, created_at: DateTime) -> Option<Transaction> {
    let from = transaction.signature?.signer.id;
    let calls: Vec<(&str, &ExtrinsicTransfer, &[ExtrinsicEvent])> = match &transaction.args {
        ExtrinsicArguments::Transfer(transfer) => vec![(transaction.method.method.as_str(), transfer, &transaction.events)],
        ExtrinsicArguments::Transfers(transfers) if transaction.success => transfers
            .calls
            .iter()
            .zip(batch_items(&transaction.events))
            .filter(|(_, (success, _))| *success)
            .map(|(call, (_, events))| (call.method.method.as_str(), &call.args, events))
            .collect(),
        ExtrinsicArguments::Transfers(transfers) => transfers.calls.iter().map(|call| (call.method.method.as_str(), &call.args, &[][..])).collect(),
        ExtrinsicArguments::Timestamp(_) | ExtrinsicArguments::Other(_) => vec![],
    };
    let asset_transfers = calls
        .into_iter()
        .filter(|(method, _, _)| [TRANSACTION_TYPE_TRANSFER_ALLOW_DEATH, TRANSACTION_TYPE_TRANSFER_KEEP_ALIVE, TRANSACTION_TYPE_TRANSFER_ALL].contains(method))
        .filter_map(|(_, transfer, events)| {
            Some(TransactionAssetTransfer {
                asset_id: chain.as_asset_id(),
                from: from.clone(),
                to: transfer.dest.id.clone(),
                value: transfer.amount(&from, events)?,
            })
        })
        .collect::<Vec<_>>();
    let (transfer, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(asset_transfers)?;
    let state = if transaction.success { TransactionState::Confirmed } else { TransactionState::Failed };

    Some(Transaction::new(
        transaction.hash,
        chain.as_asset_id(),
        transfer.from,
        transfer.to,
        None,
        TransactionType::Transfer,
        state,
        transaction.info.partial_fee.unwrap_or_default(),
        chain.as_asset_id(),
        transfer.value,
        None,
        metadata,
        created_at,
    ))
}

fn batch_items(events: &[ExtrinsicEvent]) -> impl Iterator<Item = (bool, &[ExtrinsicEvent])> {
    events.split_inclusive(|event| event.batch_item_success().is_some()).filter_map(|item| Some((item.last()?.batch_item_success()?, item)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{BATCH_ITEM_FAILURE_EVENT, BATCH_ITEM_SUCCESS_EVENT, UTILITY_PALLET};
    use crate::models::rpc::ExtrinsicMethod;
    use num_bigint::BigUint;
    use primitives::{Chain, TransactionDirection};

    #[test]
    fn map_transactions_finds_timestamp_at_any_index() {
        let block: Block = serde_json::from_str(include_str!("../../testdata/sidecar_asset_hub_block.json")).unwrap();

        assert_eq!(
            map_transactions(Chain::Polkadot, block),
            vec![Transaction::new(
                "0xabb21bccc6d18d4955b131083f9a4932411bfe354e1dd47e929793ea43e0f09e".to_string(),
                Chain::Polkadot.as_asset_id(),
                "1cG9zmMQZLHgDqnbBG13Pt2Df6PHmBNqG8EYUXQn9EdWa9j".to_string(),
                "11J9yCCuVjHNWm9gHV8EjTg3AfGkFzCLqcBHsiedorPkniV".to_string(),
                None,
                TransactionType::Transfer,
                TransactionState::Confirmed,
                BigUint::from(8_958_355u64),
                Chain::Polkadot.as_asset_id(),
                BigUint::from(100_000_000u64),
                None,
                None,
                DateTime::from_timestamp_millis(1_795_684_848_000),
            )]
        );
    }

    #[test]
    fn test_map_transactions_transfer_all() {
        for (block, hash, from, to, fee, value, created_at) in [
            (
                include_str!("../../testdata/sidecar_asset_hub_transfer_all_block.json"),
                "0x476c7683524cdde3001d6a1c9fe55cf85c6c4be1d2273cc0092218bf9d0b268b",
                "15uB96jv2qWwiMHBLa8zJkquxqVcyXquUSWfArVtTjUsj2xN",
                "16bcu1pkPP9LMUu15RMFYdrQe15u6a1Ve4GCwsHyDs4dhANM",
                8_670_082u64,
                9_991_329_918u64,
                1_796_191_968_000,
            ),
            (
                include_str!("../../testdata/sidecar_asset_hub_transfer_all_keep_alive_block.json"),
                "0xa066fc4d8cbd56d866f791469847e869f9ed5cfab55d93a8c04bbb5278c92a2d",
                "1384tp6DxxeJWnFeQChDJtbXp7q54uoG8BLmRhdW77vCi6Yc",
                "15po5Az4ad6sQfB9eYHJkCRBSCbUkBmWLWJC2CbhMkd8yj5T",
                8_720_082,
                2_263_991_279_918,
                1_796_193_552_000,
            ),
        ] {
            let block: Block = serde_json::from_str(block).unwrap();

            assert_eq!(
                map_transactions(Chain::Polkadot, block),
                vec![Transaction::new(
                    hash.to_string(),
                    Chain::Polkadot.as_asset_id(),
                    from.to_string(),
                    to.to_string(),
                    None,
                    TransactionType::Transfer,
                    TransactionState::Confirmed,
                    BigUint::from(fee),
                    Chain::Polkadot.as_asset_id(),
                    BigUint::from(value),
                    None,
                    None,
                    DateTime::from_timestamp_millis(created_at),
                )]
            );
        }
    }

    #[test]
    fn test_map_transactions_batch() {
        let block: Block = serde_json::from_str(include_str!("../../testdata/sidecar_asset_hub_batch_block.json")).unwrap();
        let sender = "15KrRgSPPo5ta7pmDfXihfdpfFRkQ2dMKS5AfjhAYGUiMNqE";
        let recipients = [
            ("16Pz3rHUJDomUn4MfJvd3xoqqgUS4ZpVurwhXtSD4ESUWq4c", 2_056_141_300_000u64),
            ("13b1egByyUZtUqn3ZVKRqLPvjXeg1UUc2eVNdSzP5peoCvRf", 7_980_766_240_700),
            ("16aV4vpCyu2jER4b9LnBtYMqocv9UGpmE5y4yyvVsWs4g3yo", 630_219_983_900),
        ];
        let asset_transfers = recipients.map(|(to, value)| TransactionAssetTransfer {
            asset_id: Chain::Polkadot.as_asset_id(),
            from: sender.to_string(),
            to: to.to_string(),
            value: BigUint::from(value),
        });

        let transactions = map_transactions(Chain::Polkadot, block);

        assert_eq!(
            transactions,
            vec![Transaction::new(
                "0x5fbda6be5df8b64d61e17b377ce543601e1f713efea6ba1223c599317fd888d7".to_string(),
                Chain::Polkadot.as_asset_id(),
                sender.to_string(),
                recipients[0].0.to_string(),
                None,
                TransactionType::Transfer,
                TransactionState::Confirmed,
                BigUint::from(13_852_058u64),
                Chain::Polkadot.as_asset_id(),
                BigUint::from(recipients[0].1),
                None,
                serde_json::to_value(TransactionAssetTransfersMetadata { asset_transfers: asset_transfers.to_vec() }).ok(),
                DateTime::from_timestamp_millis(1_795_881_288_000),
            )]
        );
        for (to, value) in recipients {
            let wallet = transactions[0].finalize(vec![to.to_string()]);
            assert_eq!((wallet.to.as_str(), wallet.value, wallet.direction, wallet.metadata), (to, BigUint::from(value), TransactionDirection::Incoming, None));
        }
    }

    #[test]
    fn test_map_transactions_batch_skips_calls_that_did_not_run() {
        let recipients = [
            "16Pz3rHUJDomUn4MfJvd3xoqqgUS4ZpVurwhXtSD4ESUWq4c",
            "13b1egByyUZtUqn3ZVKRqLPvjXeg1UUc2eVNdSzP5peoCvRf",
            "16aV4vpCyu2jER4b9LnBtYMqocv9UGpmE5y4yyvVsWs4g3yo",
        ];
        let item = |method: &str| ExtrinsicEvent {
            method: ExtrinsicMethod {
                pallet: UTILITY_PALLET.to_string(),
                method: method.to_string(),
            },
            data: serde_json::Value::Null,
        };

        for (success, items, state, expected) in [
            (
                true,
                vec![BATCH_ITEM_SUCCESS_EVENT, BATCH_ITEM_FAILURE_EVENT, BATCH_ITEM_SUCCESS_EVENT],
                TransactionState::Confirmed,
                vec![recipients[0], recipients[2]],
            ),
            (true, vec![BATCH_ITEM_SUCCESS_EVENT], TransactionState::Confirmed, vec![recipients[0]]),
            (false, vec![], TransactionState::Failed, recipients.to_vec()),
        ] {
            let mut block: Block = serde_json::from_str(include_str!("../../testdata/sidecar_asset_hub_batch_block.json")).unwrap();
            block.extrinsics[2].success = success;
            block.extrinsics[2].events = items.into_iter().map(item).collect();

            let transaction = map_transactions(Chain::Polkadot, block).remove(0);
            let transfers = transaction
                .asset_transfers_metadata()
                .map_or_else(|| vec![transaction.to.clone()], |metadata| metadata.asset_transfers.into_iter().map(|transfer| transfer.to).collect());

            assert_eq!((transaction.state, transfers), (state, expected.into_iter().map(String::from).collect::<Vec<_>>()));
        }
    }

    #[test]
    fn map_transactions_returns_empty_without_timestamp() {
        let block = Block {
            number: 1,
            extrinsics: vec![Extrinsic::mock()],
        };

        let result = map_transactions(Chain::Polkadot, block);
        assert!(result.is_empty());
    }
}
