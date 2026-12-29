use crate::constants::{TRANSACTION_TYPE_CREATE_ACCOUNT, TRANSACTION_TYPE_PATH_PAYMENT_STRICT_SEND, TRANSACTION_TYPE_PAYMENT};
use crate::models::transaction::{Payment, StellarTransactionBroadcast};
use crate::provider::balances_mapper::map_asset_id;
use num_bigint::BigUint;
use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{AssetId, SwapProvider, Transaction, TransactionAssetValue, TransactionSwapMetadata, TransactionType, chain::Chain, swap::STELLAR_REFERRAL_ADDRESS};
use std::error::Error;
use url::form_urlencoded;

pub fn encode_transaction_data(data: &str) -> String {
    form_urlencoded::Serializer::new(String::new()).append_pair("tx", data).finish()
}

pub fn map_transaction_broadcast(response: &StellarTransactionBroadcast) -> Result<String, Box<dyn Error + Sync + Send>> {
    match (response.tx_status.as_str(), &response.hash) {
        ("PENDING" | "DUPLICATE", Some(hash)) => Ok(hash.clone()),
        _ => Err(format!("Broadcast error: {}", response.error_message.as_ref().or(response.error_result_xdr.as_ref()).unwrap_or(&response.tx_status)).into()),
    }
}

pub fn map_transactions(chain: Chain, transactions: Vec<Payment>) -> Vec<Transaction> {
    transactions
        .chunk_by(|first, second| first.transaction_hash == second.transaction_hash)
        .flat_map(|payments| {
            let swap = payments
                .iter()
                .find(|payment| payment.payment_type == TRANSACTION_TYPE_PATH_PAYMENT_STRICT_SEND && payment.from.is_some() && payment.from == payment.to);
            let fee = swap.and_then(|swap| {
                payments
                    .iter()
                    .find(|payment| payment.payment_type == TRANSACTION_TYPE_PAYMENT && payment.from == swap.from && payment.to.as_deref() == Some(STELLAR_REFERRAL_ADDRESS))
            });
            let swap = swap.and_then(|swap| map_swap(chain, swap, fee));
            let absorbed_fee = fee.filter(|_| swap.is_some());
            let asset_transfers = payments
                .iter()
                .filter(|payment| absorbed_fee.is_none_or(|fee| fee.id != payment.id))
                .filter_map(|payment| map_asset_transfer(chain, payment))
                .collect();
            swap.into_iter().chain(payments.first().and_then(|payment| map_transfers(chain, payment, asset_transfers))).collect::<Vec<_>>()
        })
        .collect()
}

pub fn map_transaction_by_hash(chain: Chain, transactions: Vec<Payment>, hash: &str) -> Option<Transaction> {
    map_transactions(chain, transactions).into_iter().find(|transaction| transaction.hash() == hash)
}

fn map_swap(chain: Chain, swap: &Payment, fee: Option<&Payment>) -> Option<Transaction> {
    let from_asset = map_asset_id(chain, swap.source_asset_type.as_deref()?, swap.source_asset_issuer.as_ref(), swap.source_asset_code.as_ref())?;
    let to_asset = map_asset_id(chain, swap.asset_type.as_deref()?, swap.asset_issuer.as_ref(), swap.asset_code.as_ref())?;
    let referral_fee = fee.and_then(|payment| {
        Some(TransactionAssetValue {
            asset_id: map_asset_id(chain, payment.asset_type.as_deref()?, payment.asset_issuer.as_ref(), payment.asset_code.as_ref())?,
            value: payment.amount.clone()?,
        })
    });
    let fee_in = |asset_id: &AssetId| referral_fee.as_ref().filter(|fee| fee.asset_id == *asset_id).map_or(BigUint::ZERO, |fee| fee.value.clone());
    let from_value = swap.source_amount.clone()? + fee_in(&from_asset);
    let received = if swap.transaction_successful { &swap.amount } else { &swap.destination_min };
    let (received, to_fee) = (received.clone()?, fee_in(&to_asset));
    let to_value = (to_fee <= received).then(|| received - to_fee)?;
    let metadata = TransactionSwapMetadata::new(from_asset.clone(), from_value.clone(), to_asset, to_value, SwapProvider::StellarDex).with_referral_fee(referral_fee);
    let address = swap.from.clone()?;

    Some(Transaction::new(
        swap.transaction_hash.clone(),
        from_asset,
        address.clone(),
        address,
        None,
        TransactionType::Swap,
        swap.get_state(),
        swap.fee_charged(),
        chain.as_asset_id(),
        from_value,
        swap.get_memo(),
        serde_json::to_value(metadata).ok(),
        swap.created_at,
    ))
}

fn map_asset_transfer(chain: Chain, payment: &Payment) -> Option<TransactionAssetTransfer> {
    let asset_id = match payment.payment_type.as_str() {
        TRANSACTION_TYPE_PAYMENT => map_asset_id(chain, payment.asset_type.as_deref()?, payment.asset_issuer.as_ref(), payment.asset_code.as_ref())?,
        TRANSACTION_TYPE_CREATE_ACCOUNT => chain.as_asset_id(),
        _ => return None,
    };

    Some(TransactionAssetTransfer {
        asset: TransactionAssetValue::new(asset_id, payment.get_value()?),
        from: payment.from_address()?,
        to: payment.to_address()?,
    })
}

fn map_transfers(chain: Chain, payment: &Payment, asset_transfers: Vec<TransactionAssetTransfer>) -> Option<Transaction> {
    let moves_value = asset_transfers.iter().any(|transfer| transfer.asset.value != BigUint::ZERO);
    let asset_transfers = asset_transfers.into_iter().filter(|transfer| !moves_value || transfer.asset.value != BigUint::ZERO).collect::<Vec<_>>();
    let (transfer, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(asset_transfers)?;

    Some(Transaction::new(
        payment.transaction_hash.clone(),
        transfer.asset.asset_id,
        transfer.from,
        transfer.to,
        None,
        TransactionType::Transfer,
        payment.get_state(),
        payment.fee_charged(),
        chain.as_asset_id(),
        transfer.asset.value,
        payment.get_memo(),
        metadata,
        payment.created_at,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        models::{
            Embedded,
            transaction::{Payment, StellarTransactionBroadcast, StellarTransactionStatus},
        },
        provider::testkit::TEST_TRANSACTION_ID,
    };
    use num_bigint::BigUint;
    use primitives::{AssetId, Chain, TransactionDirection, TransactionState, asset_constants::STELLAR_USDC_ASSET_ID};

    #[test]
    fn test_encode_transaction_data_variants() {
        assert_eq!(encode_transaction_data("payload"), "tx=payload");

        let special = encode_transaction_data("tx=abc/123?&value=42 +more");
        assert_eq!(special, "tx=tx%3Dabc%2F123%3F%26value%3D42+%2Bmore");
    }

    #[test]
    fn test_map_transaction_broadcast_success() {
        let response = StellarTransactionBroadcast {
            hash: Some("test_hash_123".to_string()),
            error_message: None,
            tx_status: "PENDING".to_string(),
            error_result_xdr: None,
        };

        let result = map_transaction_broadcast(&response).unwrap();
        assert_eq!(result, "test_hash_123");
    }

    #[test]
    fn test_map_transaction_broadcast_duplicate() {
        let response = StellarTransactionBroadcast {
            hash: Some("test_hash_123".to_string()),
            error_message: None,
            tx_status: "DUPLICATE".to_string(),
            error_result_xdr: None,
        };

        assert_eq!(map_transaction_broadcast(&response).unwrap(), "test_hash_123");
    }

    #[test]
    fn test_map_transaction_broadcast_try_again_later() {
        let response = StellarTransactionBroadcast {
            hash: Some("test_hash_123".to_string()),
            error_message: None,
            tx_status: "TRY_AGAIN_LATER".to_string(),
            error_result_xdr: None,
        };

        assert_eq!(map_transaction_broadcast(&response).unwrap_err().to_string(), "Broadcast error: TRY_AGAIN_LATER");
    }

    #[test]
    fn test_map_transaction_broadcast_with_real_data() {
        let response: StellarTransactionStatus = serde_json::from_str(include_str!("../../testdata/transaction_status_success.json")).unwrap();

        let result = map_transaction_broadcast(&StellarTransactionBroadcast {
            hash: Some(response.hash),
            error_message: None,
            tx_status: "PENDING".to_string(),
            error_result_xdr: None,
        });

        assert!(result.is_ok());
        assert_eq!(result.unwrap(), "dbc69dff72e4ca7ddf47311e12da09ac5952c777d19855f95f13b0ec624f8baf");
    }

    #[test]
    fn test_map_transaction_by_hash() {
        let payments: Embedded<Payment> = serde_json::from_str(include_str!("../../testdata/transaction_by_hash.json")).unwrap();
        let transaction = map_transaction_by_hash(Chain::Stellar, payments._embedded.records, TEST_TRANSACTION_ID).unwrap();

        assert_eq!(transaction.hash(), TEST_TRANSACTION_ID);
        assert_eq!(transaction.from, "GFROM");
        assert_eq!(transaction.to, "GTO");
        assert_eq!(transaction.memo, Some("49639518".to_string()));
        assert_eq!(transaction.fee, BigUint::from(1500u32), "the fee comes from the joined transaction, not a constant");
    }

    #[test]
    fn test_a_payment_without_a_joined_transaction_falls_back_to_the_base_fee() {
        let payment: Payment = serde_json::from_str(
            r#"{"id":"1","transaction_successful":true,"transaction_hash":"h","type":"payment","asset_type":"native","from":"GFROM","to":"GTO","amount":"0.0001","created_at":"2026-01-11T05:10:52Z","transaction":null}"#,
        )
        .unwrap();

        assert_eq!(map_transaction_by_hash(Chain::Stellar, vec![payment], "h").unwrap().fee, BigUint::from(100u32));
    }

    #[test]
    fn test_map_transactions_token_payment() {
        let records = serde_json::from_str::<Embedded<Payment>>(include_str!("../../testdata/transaction_token_payment.json")).unwrap()._embedded.records;
        let created_at = records[0].created_at;

        assert_eq!(
            map_transactions(Chain::Stellar, records),
            vec![Transaction::new(
                "20bb73b79b4c0a218150d4f05fcc68c0df887659edfa733da9aa70866b94383d".to_string(),
                STELLAR_USDC_ASSET_ID.clone(),
                "GAUA7XL5K54CC2DDGP77FJ2YBHRJLT36CPZDXWPM6MP7MANOGG77PNJU".to_string(),
                "GAEGSLTLBJD6GP7USHBTCQNK5EOGA7JFWLS776XOZOUIY7K7IFZG4DZQ".to_string(),
                None,
                TransactionType::Transfer,
                TransactionState::Confirmed,
                BigUint::from(200u32),
                Chain::Stellar.as_asset_id(),
                BigUint::from(787_200_000u32),
                None,
                None,
                created_at,
            )]
        );
    }

    #[test]
    fn test_map_transactions_batch_payments() {
        let records = serde_json::from_str::<Embedded<Payment>>(include_str!("../../testdata/transaction_batch_payments.json")).unwrap()._embedded.records;
        let sender = "GAUA7XL5K54CC2DDGP77FJ2YBHRJLT36CPZDXWPM6MP7MANOGG77PNJU";
        let created_account = "GBDIQ6IIXJPH7NUHLW6UUYIDXWIAQQUXNBR3NHHWCJT7JO33IM6FW3KA";
        let batches = [
            (
                "36bbb421fc0c6886d43a9cebc7bdced87d46d75639254dbf48443647e53190aa",
                [(created_account, 60_000_000u32), ("GCAQSQVXUJZPDND4EUWQYRCJ64IGQ3REQK2CVSXHUQQ26GCTEMIGJDSC", 900_000)],
            ),
            (
                "334a6717056f95bc6787b5a5ec02c014f598ad3c2ef3d3765927cbb3e2ff9891",
                [
                    ("GBTGXMMRSEHZ2ZOLBI4KAF2XLNDMTN3OR4IUQGUBMAEAF5RHUPFX6CNX", 30_900_000),
                    ("GCAQSQVXUJZPDND4EUWQYRCJ64IGQ3REQK2CVSXHUQQ26GCTEMIGJDSC", 1_100_000),
                ],
            ),
        ];

        let transactions = map_transactions(Chain::Stellar, records.clone());

        assert_eq!(transactions.len(), batches.len(), "one record per transaction hash");
        for (transaction, (hash, recipients)) in transactions.iter().zip(batches) {
            assert_eq!((transaction.hash(), transaction.to.as_str(), transaction.value.clone()), (hash, recipients[0].0, BigUint::from(recipients[0].1)));
            assert_eq!(
                transaction.asset_transfers_metadata().unwrap().asset_transfers,
                recipients.map(|(to, value)| TransactionAssetTransfer {
                    asset: TransactionAssetValue::new(STELLAR_USDC_ASSET_ID.clone(), BigUint::from(value)),
                    from: sender.to_string(),
                    to: to.to_string(),
                }),
                "the zero XLM account creation is dropped beside the USDC it carries"
            );
            for (to, value) in recipients {
                let wallet = transaction.finalize(vec![to.to_string()]);
                assert_eq!((wallet.to.as_str(), wallet.value, wallet.direction, wallet.metadata), (to, BigUint::from(value), TransactionDirection::Incoming, None));
            }
        }
        assert_eq!(
            map_transactions(Chain::Stellar, records[..1].to_vec())
                .iter()
                .map(|transaction| (transaction.to.as_str(), transaction.value.clone(), transaction.metadata.clone()))
                .collect::<Vec<_>>(),
            vec![(created_account, BigUint::ZERO, None)],
            "an account creation alone is still recorded"
        );
    }

    #[test]
    fn test_map_transactions_swap_records_what_left_the_wallet_and_what_it_kept() {
        let records = || serde_json::from_str::<Embedded<Payment>>(include_str!("../../testdata/transaction_swap_path_payment.json")).unwrap()._embedded.records;
        let fee_payment = |asset: &str, amount: &str| -> Payment {
            serde_json::from_str(&format!(
                r#"{{"id":"2","transaction_successful":true,"transaction_hash":"b652bc89d2c3b29573a512d76088d8fc3108298947451197af019709185f2ef2","type":"payment",{asset},"from":"GCVQA5JVHNDJFPODJZU6BM7H5344VK2KGBFXSUUEP7ZH3T5DXGMCR6NL","to":"{STELLAR_REFERRAL_ADDRESS}","amount":"{amount}","created_at":"2026-10-25T04:21:03Z","transaction":{{"memo":null,"fee_charged":"300"}}}}"#
            ))
            .unwrap()
        };
        let usdc = AssetId::from_token(Chain::Stellar, "GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN::USDC");
        let swap = |fee: Option<Payment>| {
            let transactions = map_transactions(Chain::Stellar, [records(), fee.into_iter().collect()].concat());
            assert_eq!(transactions.len(), 1, "Gem's fee payment is part of the swap, not a transfer of its own");
            assert_eq!(transactions[0].transaction_type, TransactionType::Swap);
            serde_json::from_value::<TransactionSwapMetadata>(transactions[0].metadata.clone().unwrap()).unwrap()
        };
        let xlm_fee = swap(Some(fee_payment(r#""asset_type":"native""#, "0.0100170")));
        let usdc_fee = swap(Some(fee_payment(
            r#""asset_type":"credit_alphanum4","asset_code":"USDC","asset_issuer":"GA5ZSEJYB37JRC5AVCIA5MOP4RHTM335X2KGX3IHOJAPP5RE34K4KZVN""#,
            "0.0017163",
        )));

        assert_eq!(
            swap(None),
            TransactionSwapMetadata::new(Chain::Stellar.as_asset_id(), BigUint::from(20_034_027u32), usdc.clone(), BigUint::from(3_432_692u32), SwapProvider::StellarDex)
        );
        assert_eq!((xlm_fee.from.value, xlm_fee.to.value), (BigUint::from(20_134_197u32), BigUint::from(3_432_692u32)), "the XLM paid includes Gem's fee");
        assert_eq!((usdc_fee.from.value, usdc_fee.to.value), (BigUint::from(20_034_027u32), BigUint::from(3_415_529u32)), "the USDC kept excludes Gem's fee");
        assert_eq!(
            usdc_fee.referral_fee,
            Some(TransactionAssetValue {
                asset_id: usdc,
                value: BigUint::from(17_163u32),
            })
        );
        assert_eq!(
            map_transaction_by_hash(Chain::Stellar, records(), "b652bc89d2c3b29573a512d76088d8fc3108298947451197af019709185f2ef2").unwrap().transaction_type,
            TransactionType::Swap
        );
    }

    #[test]
    fn test_map_transactions_failed_swap_records_the_least_it_would_have_accepted() {
        let records = serde_json::from_str::<Embedded<Payment>>(include_str!("../../testdata/transaction_swap_failed.json")).unwrap()._embedded.records;
        let [swap, xlm_fee] = records.try_into().unwrap();
        let usdc_fee = Payment {
            asset_type: swap.asset_type.clone(),
            asset_code: swap.asset_code.clone(),
            asset_issuer: swap.asset_issuer.clone(),
            ..xlm_fee.clone()
        };

        for (fee, from_value, to_value) in [(xlm_fee, 2_000_000u32, 229_595u32), (usdc_fee, 1_990_000, 219_595)] {
            let transactions = map_transactions(Chain::Stellar, vec![swap.clone(), fee]);
            let metadata = transactions[0].swap_metadata().unwrap();

            assert_eq!((transactions.len(), &transactions[0].state), (1, &TransactionState::Failed));
            assert_eq!((metadata.from.value, metadata.to.value), (BigUint::from(from_value), BigUint::from(to_value)));
        }
    }

    #[test]
    fn test_map_transactions_swap_keeps_a_payment_to_someone_else() {
        let records = serde_json::from_str::<Embedded<Payment>>(include_str!("../../testdata/transaction_swap_path_payment.json")).unwrap()._embedded.records;
        let payment: Payment = serde_json::from_str(
            r#"{"id":"2","transaction_successful":true,"transaction_hash":"b652bc89d2c3b29573a512d76088d8fc3108298947451197af019709185f2ef2","type":"payment","asset_type":"native","from":"GCVQA5JVHNDJFPODJZU6BM7H5344VK2KGBFXSUUEP7ZH3T5DXGMCR6NL","to":"GTHIRD","amount":"1.0000000","created_at":"2026-10-25T04:21:03Z","transaction":{"memo":null,"fee_charged":"200"}}"#,
        )
        .unwrap();

        let transactions = map_transactions(Chain::Stellar, [records, vec![payment]].concat());

        assert_eq!(
            transactions.iter().map(|transaction| transaction.transaction_type.clone()).collect::<Vec<_>>(),
            vec![TransactionType::Swap, TransactionType::Transfer]
        );
        assert_eq!((transactions[1].to.as_str(), transactions[1].value.clone()), ("GTHIRD", BigUint::from(10_000_000u32)));
    }
}
