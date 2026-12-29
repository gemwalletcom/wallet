use std::borrow::Cow;

use super::parsers::{ProtocolParser, ProtocolParsers};
use super::transaction_payload::{Erc20ApprovalPayload, Erc20TransferPayload, NftTransferPayload, TransactionPayload};
use crate::{
    address::ethereum_address_checksum,
    rpc::model::{Transaction, TransactionReceipt},
};
use num_bigint::BigUint;
use primitives::{
    AssetId, DateTime, NFTAssetId, OptionStringExt, Transaction as PrimitivesTransaction, TransactionType,
    chain::Chain,
    hex::decode_hex_utf8,
    transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata, TransactionAssetValue, TransactionNFTTransferMetadata},
};

pub struct EthereumMapper;

impl EthereumMapper {
    pub fn map_transaction(chain: Chain, transaction: &Transaction, transaction_receipt: &TransactionReceipt, timestamp: &BigUint) -> Option<PrimitivesTransaction> {
        Self::map_transaction_with_parsers(chain, transaction, transaction_receipt, timestamp, &[])
    }

    pub fn map_transaction_with_parser(chain: Chain, transaction: &Transaction, transaction_receipt: &TransactionReceipt, timestamp: &BigUint, parser: Option<&'static ProtocolParser>) -> Option<PrimitivesTransaction> {
        match parser {
            Some(parser) => Self::map_transaction_with_parsers(chain, transaction, transaction_receipt, timestamp, &[parser]),
            None => Self::map_transaction(chain, transaction, transaction_receipt, timestamp),
        }
    }

    pub fn map_transaction_with_parsers(chain: Chain, transaction: &Transaction, transaction_receipt: &TransactionReceipt, timestamp: &BigUint, parsers: &[&'static ProtocolParser]) -> Option<PrimitivesTransaction> {
        let transaction = match transaction.calls.as_ref().and_then(|calls| calls.last()) {
            Some(call) => Cow::Owned(Transaction {
                from: transaction.from.clone(),
                gas: transaction.gas,
                gas_price: transaction.gas_price.clone(),
                hash: transaction.hash.clone(),
                input: call.input.clone(),
                to: call.to.clone(),
                value: call.value.clone(),
                calls: None,
            }),
            None => Cow::Borrowed(transaction),
        };
        let transaction = transaction.as_ref();
        let transaction_receipt = transaction_receipt.strip_system_logs(chain);
        let transaction_receipt = transaction_receipt.with_missing_fields(transaction);
        let transaction_receipt = transaction_receipt.as_ref();
        let state = transaction_receipt.get_state();
        let hash = transaction.hash.clone();
        let value = transaction.value.clone();
        let fee = transaction_receipt.get_fee();
        let fee_asset_id = chain.as_asset_id();
        let from = ethereum_address_checksum(&transaction.from.clone()).ok()?;
        let to = ethereum_address_checksum(&transaction.to.clone().unwrap_or_default()).ok()?;
        let created_at = DateTime::from_timestamp(timestamp.clone().try_into().ok()?);

        let payload = TransactionPayload::from_transaction(transaction, transaction_receipt, &from, &to);

        if transaction.to.is_some()
            && transaction.input.len() >= 8
            && let Some(parsed) = ProtocolParsers::map_transaction_with_parsers(&chain, transaction, transaction_receipt, created_at, parsers)
        {
            return Some(parsed);
        }

        let build_nft_transfer = |transfer: NftTransferPayload| {
            let metadata = TransactionNFTTransferMetadata::from_asset_id(NFTAssetId::new(chain, &transfer.contract_address, &transfer.token_id.to_string()));

            PrimitivesTransaction::new(
                hash.clone(),
                AssetId::from_chain(chain),
                from.clone(),
                transfer.to,
                None,
                TransactionType::TransferNFT,
                state,
                fee.clone(),
                fee_asset_id.clone(),
                BigUint::from(0u32),
                None,
                serde_json::to_value(metadata).ok(),
                created_at,
            )
        };

        let build_erc20_transfer = |transfer: Erc20TransferPayload| {
            let (asset_id, value) = AssetId::from_token(chain, &transfer.contract_address).mirror_to_native(transfer.value);
            PrimitivesTransaction::new(
                hash.clone(),
                asset_id,
                transfer.from,
                transfer.to,
                None,
                TransactionType::Transfer,
                state,
                fee.clone(),
                fee_asset_id.clone(),
                value,
                None,
                None,
                created_at,
            )
            .with_data(Some(transaction.input.clone()))
        };

        let build_erc20_approval = |approval: Erc20ApprovalPayload| {
            let (asset_id, value) = AssetId::from_token(chain, &approval.contract_address).mirror_to_native(approval.value);
            PrimitivesTransaction::new(
                hash.clone(),
                asset_id,
                from.clone(),
                approval.spender,
                None,
                TransactionType::TokenApproval,
                state,
                fee.clone(),
                fee_asset_id.clone(),
                value,
                None,
                None,
                created_at,
            )
        };

        let build_native_asset_transaction = |transaction_type: TransactionType, memo: Option<String>, data: Option<String>| {
            PrimitivesTransaction::new(
                hash.clone(),
                chain.as_asset_id(),
                from.clone(),
                to.clone(),
                None,
                transaction_type,
                state,
                fee.clone(),
                fee_asset_id.clone(),
                value.clone(),
                memo,
                None,
                created_at,
            )
            .with_data(data)
        };

        let transaction = match payload {
            TransactionPayload::NativeTransfer => build_native_asset_transaction(TransactionType::Transfer, None, None),
            TransactionPayload::NativeTransferWithCallData => {
                let memo = decode_hex_utf8(&transaction.input).non_empty();
                build_native_asset_transaction(TransactionType::Transfer, memo, Some(transaction.input.clone()))
            }
            TransactionPayload::Erc20Approve(approval) => build_erc20_approval(approval),
            TransactionPayload::Erc20Transfer(transfer) => PrimitivesTransaction {
                metadata: Self::asset_transfers_metadata(chain, transaction_receipt, &from, &to),
                ..build_erc20_transfer(transfer)
            },
            TransactionPayload::Erc721Transfer(transfer) | TransactionPayload::Erc1155Transfer(transfer) => build_nft_transfer(transfer),
            TransactionPayload::SmartContractCall => PrimitivesTransaction {
                metadata: Self::asset_transfers_metadata(chain, transaction_receipt, &from, &to),
                ..build_native_asset_transaction(TransactionType::SmartContractCall, None, Some(transaction.input.clone()))
            },
            TransactionPayload::Unknown => return None,
        };
        Some(transaction)
    }

    fn asset_transfers_metadata(chain: Chain, receipt: &TransactionReceipt, from: &str, to: &str) -> Option<serde_json::Value> {
        let erc20_transfers = TransactionPayload::erc20_transfer_events(receipt).collect::<Vec<_>>();
        if erc20_transfers.len() < 2 && erc20_transfers.iter().all(|transfer| transfer.involves(from) || transfer.involves(to)) {
            return None;
        }

        let asset_transfers = TransactionAssetTransfer::combine(erc20_transfers.into_iter().map(|transfer| {
            let (asset_id, value) = AssetId::from_token(chain, &transfer.contract_address).mirror_to_native(transfer.value);
            TransactionAssetTransfer {
                asset: TransactionAssetValue::new(asset_id, value),
                from: transfer.from,
                to: transfer.to,
            }
        }));
        serde_json::to_value(TransactionAssetTransfersMetadata { asset_transfers }).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::testkit::TEST_TRANSACTION_ID;
    use crate::rpc::model::{Log, Transaction, TransactionReceipt};
    use crate::rpc::transaction_payload::{INPUT_0X, TRANSFER_TOPIC};
    use num_bigint::BigUint;
    use primitives::hex;
    use primitives::{
        Chain, JsonRpcResult, TransactionDirection, TransactionState, TransactionSwapMetadata,
        asset_constants::{ARBITRUM_USDC_ASSET_ID, ARBITRUM_USDT_ASSET_ID, ETHEREUM_DAI_ASSET_ID, ETHEREUM_USDC_ASSET_ID, ETHEREUM_USDT_ASSET_ID},
        contract_constants::{ETHEREUM_YO_PROTOCOL_CONTRACT, UNISWAP_PERMIT2_CONTRACT},
        testkit::json_rpc::load_json_rpc_result,
    };

    #[test]
    fn test_map_smart_contract_call() {
        let contract_call_tx = load_json_rpc_result::<Transaction>(include_str!("../../testdata/contract_call_tx.json"));
        let contract_call_receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/contract_call_tx_receipt.json"));

        let transaction = EthereumMapper::map_transaction(Chain::Ethereum, &contract_call_tx, &contract_call_receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(transaction.hash(), "0x876707912c2d625723aa14bf268d83ede36c2657c70da500628e40e6b51577c9");
        assert_eq!(transaction.from, "0x39ab5f6f1269590225EdAF9ad4c5967B09243747");
        assert_eq!(transaction.to, "0xB907Dcc926b5991A149d04Cb7C0a4a25dC2D8f9a");
        assert_eq!(transaction.data, Some(contract_call_tx.input));
    }

    #[test]
    fn test_erc20_transfer() {
        let erc20_transfer_tx = serde_json::from_value::<JsonRpcResult<Transaction>>(serde_json::from_str(include_str!("../../testdata/transfer_erc20.json")).unwrap())
            .unwrap()
            .result;
        let erc20_transfer_receipt = serde_json::from_value::<JsonRpcResult<TransactionReceipt>>(serde_json::from_str(include_str!("../../testdata/transfer_erc20_receipt.json")).unwrap())
            .unwrap()
            .result;

        let transaction = EthereumMapper::map_transaction(Chain::Arbitrum, &erc20_transfer_tx, &erc20_transfer_receipt, &BigUint::from(1735671600u64)).unwrap();
        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.asset_id, ARBITRUM_USDT_ASSET_ID.clone());
        assert_eq!(transaction.from, "0x8d7460E51bCf4eD26877cb77E56f3ce7E9f5EB8F");
        assert_eq!(transaction.to, "0x2Fc617E933a52713247CE25730f6695920B3befe");
        assert_eq!(transaction.value, BigUint::from(4801292u64));
        assert_eq!(transaction.metadata, None);
    }

    #[test]
    fn test_erc20_transfer_event_of_another_wallet_or_contract() {
        let (token, other_token) = ("0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48", "0xdAC17F958D2ee523a2206206994597C13D831ec7");
        let sender = "0x1111111111111111111111111111111111111111";
        let wallet = "0x2222222222222222222222222222222222222222";
        let recipient = "0x3333333333333333333333333333333333333333";
        let transaction = Transaction {
            from: sender.to_string(),
            ..Transaction::mock_erc20_transfer(token)
        };
        let map = |logs: Vec<Log>| EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &TransactionReceipt { logs, ..TransactionReceipt::mock() }, &BigUint::from(1_796_080_451u64)).unwrap();

        let fake = map(vec![Log::mock_erc20_transfer(token, wallet, recipient, 1_000)]);
        assert_eq!((fake.transaction_type.clone(), fake.from.as_str(), fake.to.as_str()), (TransactionType::SmartContractCall, sender, token));

        let sent = map(vec![
            Log::mock_erc20_transfer(other_token, wallet, recipient, 1_000),
            Log::mock_erc20_transfer(token, sender, recipient, 2_000),
            Log::mock_erc20_transfer(token, sender, wallet, 20),
        ]);
        assert_eq!(
            (sent.transaction_type, sent.asset_id, sent.from.as_str(), sent.to.as_str(), sent.value),
            (TransactionType::Transfer, ETHEREUM_USDC_ASSET_ID.clone(), sender, recipient, BigUint::from(2_000u32))
        );
    }

    #[test]
    fn test_reverted_erc20_transfer() {
        let transfer = load_json_rpc_result::<Transaction>(include_str!("../../testdata/transfer_erc20_reverted.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/transfer_erc20_reverted_receipt.json"));

        let transaction = EthereumMapper::map_transaction(Chain::Arbitrum, &transfer, &receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(transaction.state, TransactionState::Reverted);
        assert_eq!(
            (transaction.transaction_type, transaction.asset_id, transaction.to, transaction.value),
            (
                TransactionType::Transfer,
                AssetId::from_token(Chain::Arbitrum, "0x912CE59144191C1204E64559FE8253a0e49E6548"),
                ethereum_address_checksum("0xc36655981eee097a8495ff11ed7ad0b9367f63e6").unwrap(),
                BigUint::from(3_000_000_000_000_000_000_000u128),
            )
        );
    }

    #[test]
    fn test_reverted_transaction_keeps_what_the_sender_requested() {
        for (transaction, receipt) in [
            (include_str!("../../testdata/transfer_erc20.json"), include_str!("../../testdata/transfer_erc20_receipt.json")),
            (include_str!("../../testdata/approve.json"), include_str!("../../testdata/approve_receipt.json")),
        ] {
            let transaction = load_json_rpc_result::<Transaction>(transaction);
            let receipt = load_json_rpc_result::<TransactionReceipt>(receipt);
            let reverted_receipt = TransactionReceipt {
                status: Some("0x0".to_string()),
                logs: vec![],
                ..receipt.clone()
            };
            let map = |receipt: &TransactionReceipt| EthereumMapper::map_transaction(Chain::Ethereum, &transaction, receipt, &BigUint::from(1735671600u64)).unwrap();

            assert_eq!(
                map(&reverted_receipt),
                PrimitivesTransaction {
                    state: TransactionState::Reverted,
                    ..map(&receipt)
                }
            );
        }
    }

    #[test]
    fn test_receipt_without_status_fails_when_it_spent_all_gas_without_logs() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/transfer_erc20.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(&include_str!("../../testdata/transfer_erc20_receipt.json").replace("\"status\"", "\"root\""));
        let out_of_gas = TransactionReceipt {
            gas_used: transaction.gas.into(),
            logs: vec![],
            ..receipt.clone()
        };
        let native_transfer = Transaction {
            to: transaction.to.clone(),
            value: BigUint::from(1u8),
            ..Transaction::mock()
        };
        let native_receipt = TransactionReceipt { status: None, ..TransactionReceipt::mock() };

        for (transaction, receipt, expected) in [
            (&transaction, &receipt, TransactionState::Confirmed),
            (&transaction, &out_of_gas, TransactionState::Reverted),
            (&native_transfer, &native_receipt, TransactionState::Confirmed),
        ] {
            let mapped = EthereumMapper::map_transaction(Chain::Ethereum, transaction, receipt, &BigUint::from(1735671600u64)).unwrap();
            assert_eq!(mapped.state, expected);
        }
    }

    #[test]
    fn test_receipt_without_gas_price_takes_the_price_of_its_transaction() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/optimism_pre_bedrock_native_transfer_transaction.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/optimism_pre_bedrock_native_transfer_receipt.json"));

        let mapped = EthereumMapper::map_transaction(Chain::Optimism, &transaction, &receipt, &BigUint::from(1671101783u64)).unwrap();

        assert_eq!(receipt.effective_gas_price, None);
        assert_eq!(mapped.state, TransactionState::Confirmed);
        assert_eq!(mapped.value, BigUint::from(11_077_976_700_382_924u64));
        assert_eq!(mapped.fee, BigUint::from(48_243_410_411_748u64));
    }

    #[test]
    fn test_arc_usdc_token_transfer_maps_to_native() {
        let transfer = load_json_rpc_result::<Transaction>(include_str!("../../testdata/arc_usdc_token_transfer.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/arc_usdc_token_transfer_receipt.json"));

        let transaction = EthereumMapper::map_transaction(Chain::Arc, &transfer, &receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.asset_id, AssetId::from_chain(Chain::Arc));
        assert_eq!(transaction.to, "0x4cD00E387622C35bDDB9b4c962C136462338BC31");
        assert_eq!(transaction.value, BigUint::from(6_219_848_000_000_000_000u64));
        assert_eq!(transaction.metadata, None);
    }

    #[test]
    fn test_abstract_native_transfer_ignores_base_token_system_logs() {
        let transfer = load_json_rpc_result::<Transaction>(include_str!("../../testdata/abstract_native_transfer_transaction.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/abstract_native_transfer_receipt.json"));

        let transaction = EthereumMapper::map_transaction(Chain::Abstract, &transfer, &receipt, &BigUint::from(1778047151u64)).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.asset_id, AssetId::from_chain(Chain::Abstract));
        assert_eq!(transaction.to, "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266");
        assert_eq!(transaction.value, BigUint::from(63_163_099_999_998u64));
        assert_eq!(transaction.metadata, None);
    }

    #[test]
    fn test_map_transaction_by_hash() {
        let transaction = serde_json::from_value::<JsonRpcResult<Transaction>>(serde_json::from_str(include_str!("../../testdata/transfer_nft_eip721.json")).unwrap())
            .unwrap()
            .result;
        let transaction_receipt = serde_json::from_value::<JsonRpcResult<TransactionReceipt>>(serde_json::from_str(include_str!("../../testdata/transfer_nft_eip721_receipt.json")).unwrap())
            .unwrap()
            .result;

        let transaction = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &transaction_receipt, &BigUint::from(1735671600u64)).unwrap();
        assert_eq!(transaction.hash(), TEST_TRANSACTION_ID);
        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);

        assert_eq!(transaction.asset_id, AssetId::from_chain(Chain::Ethereum));
        assert_eq!(transaction.from, "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4");
        assert_eq!(transaction.to, "0xf1158986419F6058231b0Dbd7A78Ff0674ebBc50");
        assert_eq!(transaction.value, BigUint::from(0u64));
        assert_eq!(
            transaction.metadata,
            Some(serde_json::json!({
                "assetId": "ethereum_0x47A00fC8590C11bE4c419D9Ae50DEc267B6E24ee::9143"
            }))
        );
    }

    #[test]
    fn test_nft_eip721_safe_transfer() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/transfer_nft_eip721_safe_transfer.json"));
        let transaction_receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/transfer_nft_eip721_safe_transfer_receipt.json"));

        let transaction = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &transaction_receipt, &BigUint::from(1782990479u64)).unwrap();
        assert_eq!(transaction.hash(), "0x13bac6f98a228d71e9e31641629c0c0d8b2c46f93cfe4eafee5371548ab374ca");
        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);
        assert_eq!(transaction.asset_id, AssetId::from_chain(Chain::Ethereum));
        assert_eq!(transaction.from, "0x3835e41EA342975eEEF8AaCf0c3809A38F6c04f1");
        assert_eq!(transaction.to, "0x951454CaD517FcB54a5A60f20C934Df90966b2a7");
        assert_eq!(transaction.value, BigUint::from(0u64));
        assert_eq!(
            transaction.metadata,
            Some(serde_json::json!({
                "assetId": "ethereum_0x47A00fC8590C11bE4c419D9Ae50DEc267B6E24ee::3757"
            }))
        );
    }

    #[test]
    fn test_nft_eip1155_transfer() {
        let transaction = serde_json::from_value::<JsonRpcResult<Transaction>>(serde_json::from_str(include_str!("../../testdata/transfer_nft_eip1155.json")).unwrap())
            .unwrap()
            .result;
        let transaction_receipt = serde_json::from_value::<JsonRpcResult<TransactionReceipt>>(serde_json::from_str(include_str!("../../testdata/transfer_nft_eip1155_receipt.json")).unwrap())
            .unwrap()
            .result;

        let transaction = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &transaction_receipt, &BigUint::from(1735671600u64)).unwrap();
        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);

        assert_eq!(transaction.asset_id, AssetId::from_chain(Chain::Ethereum));
        assert_eq!(transaction.from, "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4");
        assert_eq!(transaction.to, "0xEE67a32a55318a211CE4BB5051Ed98c679851143");
        assert_eq!(transaction.value, BigUint::from(0u64));
        assert_eq!(
            transaction.metadata,
            Some(serde_json::json!({
                "assetId": "ethereum_0xD4416b13d2b3a9aBae7AcD5D6C2BbDBE25686401::78312089388574796712357673212383836573632856632295981350303734331484536429721"
            }))
        );
    }

    #[test]
    fn test_smart_contract_erc20_transfer() {
        let sc_erc20_tx = serde_json::from_value::<JsonRpcResult<Transaction>>(serde_json::from_str(include_str!("../../testdata/contract_erc20_tx.json")).unwrap())
            .unwrap()
            .result;
        let sc_erc20_receipt = serde_json::from_value::<JsonRpcResult<TransactionReceipt>>(serde_json::from_str(include_str!("../../testdata/contract_erc20_receipt.json")).unwrap())
            .unwrap()
            .result;

        let transaction = EthereumMapper::map_transaction(Chain::Arbitrum, &sc_erc20_tx, &sc_erc20_receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.asset_id, ARBITRUM_USDC_ASSET_ID.clone());
        assert_eq!(transaction.from, "0x2Df1c51E09aECF9cacB7bc98cB1742757f163dF7");
        assert_eq!(transaction.to, "0x0D9DAB1A248f63B0a48965bA8435e4de7497a3dC");
        assert_eq!(transaction.value, BigUint::from(930678651u64));
        assert_eq!(transaction.data, Some(sc_erc20_tx.input));
    }

    #[test]
    fn test_smart_contract_batch_erc20_transfers() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/arbitrum_hyperliquid_batch_withdrawal_transaction.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/arbitrum_hyperliquid_batch_withdrawal_receipt.json"));

        let mapped = EthereumMapper::map_transaction(Chain::Arbitrum, &transaction, &receipt, &BigUint::from(1_786_655_440u64)).unwrap();
        assert_eq!(mapped.transaction_type, TransactionType::SmartContractCall);
        let metadata = mapped.asset_transfers_metadata().unwrap();
        assert_eq!(metadata.asset_transfers.len(), 2);
        assert!(metadata.asset_transfers.iter().all(|transfer| transfer.asset.asset_id == ARBITRUM_USDC_ASSET_ID.clone()));

        let first = mapped.finalize(vec!["0x6b3edb41b7a42d420a720d7a29a27a160af0c64d".to_string()]);
        assert_eq!(first.transaction_type, TransactionType::Transfer);
        assert_eq!(first.asset_id, ARBITRUM_USDC_ASSET_ID.clone());
        assert_eq!(first.from, "0x2Df1c51E09aECF9cacB7bc98cB1742757f163dF7");
        assert_eq!(first.to, "0x6B3EdB41B7a42d420a720D7a29a27a160aF0c64d");
        assert_eq!(first.value, BigUint::from(81447000u64));

        let second = mapped.finalize(vec!["0x59642dd5b10066a6d8545bf6b378ea99edc46cca".to_string()]);
        assert_eq!(second.transaction_type, TransactionType::Transfer);
        assert_eq!(second.asset_id, ARBITRUM_USDC_ASSET_ID.clone());
        assert_eq!(second.value, BigUint::from(90810000u64));

        let mut transfers_only_receipt = receipt.clone();
        transfers_only_receipt.logs.retain(|log| log.topics.first().is_some_and(|topic| topic == TRANSFER_TOPIC));
        let transfers_only = EthereumMapper::map_transaction(Chain::Arbitrum, &transaction, &transfers_only_receipt, &BigUint::from(1_786_655_440u64)).unwrap();
        let metadata = transfers_only.asset_transfers_metadata().unwrap();
        assert_eq!(metadata.asset_transfers.len(), 2);

        let mut mixed_assets_receipt = receipt.clone();
        mixed_assets_receipt.logs[2].address = "0x0000000000000000000000000000000000000001".to_string();
        let mixed_assets = EthereumMapper::map_transaction(Chain::Arbitrum, &transaction, &mixed_assets_receipt, &BigUint::from(1_786_655_440u64)).unwrap();
        let metadata = mixed_assets.asset_transfers_metadata().unwrap();
        assert_eq!(metadata.asset_transfers.len(), 2);
        assert_ne!(metadata.asset_transfers[0].asset.asset_id, metadata.asset_transfers[1].asset.asset_id);

        let mut repeated_destination_receipt = receipt;
        repeated_destination_receipt.logs[2].topics[2] = repeated_destination_receipt.logs[0].topics[2].clone();
        let merged = EthereumMapper::map_transaction(Chain::Arbitrum, &transaction, &repeated_destination_receipt, &BigUint::from(1_786_655_440u64)).unwrap();
        let metadata = merged.asset_transfers_metadata().unwrap();
        assert_eq!(metadata.asset_transfers.len(), 1);
        assert_eq!(metadata.asset_transfers[0].asset.value, BigUint::from(172_257_000u64));
    }

    #[test]
    fn test_smart_contract_call_transfers_between_other_parties() {
        let usdc = "0xA0b86991c6218b36c1d19d4a2e9eB0cE3606eB48";
        let entry_point = "0x0000000071727De22E5E9D8BAf0edAc6f37da032";
        let account = "0x2222222222222222222222222222222222222222";
        let recipient = "0x3333333333333333333333333333333333333333";
        let paymaster = "0x4444444444444444444444444444444444444444";
        let transaction = Transaction {
            from: "0x1111111111111111111111111111111111111111".to_string(),
            gas: 300_000,
            input: "0x765e827f".to_string(),
            to: Some(entry_point.to_string()),
            ..Transaction::mock()
        };
        let event = Log {
            address: entry_point.to_string(),
            topics: vec!["0xbb47ee3e183a558b1a2ff0874b079f3fc5478b7454eacf2bfc5af2ff5878f972".to_string()],
            data: INPUT_0X.to_string(),
            transaction_hash: None,
        };
        let receipt = TransactionReceipt {
            gas_used: BigUint::from(168_434u32),
            logs: vec![
                event.clone(),
                Log::mock_erc20_transfer(usdc, account, recipient, 86_000_000),
                Log::mock_erc20_transfer(usdc, account, paymaster, 73_028),
                event.clone(),
            ],
            ..TransactionReceipt::mock()
        };

        let mapped = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &receipt, &BigUint::from(1_796_080_451u64)).unwrap();
        assert_eq!(mapped.transaction_type, TransactionType::SmartContractCall);
        assert!(mapped.addresses().contains(&recipient.to_string()));

        let received = mapped.finalize(vec![recipient.to_string()]);
        assert_eq!(received.transaction_type, TransactionType::Transfer);
        assert_eq!(received.direction, TransactionDirection::Incoming);
        assert_eq!(received.asset_id, ETHEREUM_USDC_ASSET_ID.clone());
        assert_eq!(received.from, account);
        assert_eq!(received.to, recipient);
        assert_eq!(received.value, BigUint::from(86_000_000u32));

        let single_transfer_receipt = TransactionReceipt {
            logs: vec![event.clone(), Log::mock_erc20_transfer(usdc, account, recipient, 86_000_000), event.clone()],
            ..receipt.clone()
        };
        let single_transfer = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &single_transfer_receipt, &BigUint::from(1_796_080_451u64)).unwrap();
        assert_eq!(single_transfer.finalize(vec![recipient.to_string()]).value, BigUint::from(86_000_000u32));

        let refunded_receipt = TransactionReceipt {
            logs: [receipt.logs.clone(), vec![Log::mock_erc20_transfer(usdc, paymaster, account, 20_000)]].concat(),
            ..receipt.clone()
        };
        let refunded = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &refunded_receipt, &BigUint::from(1_796_080_451u64)).unwrap();
        let sent = refunded.finalize(vec![account.to_string()]);
        assert_eq!(
            (sent.transaction_type, sent.direction, sent.to.as_str(), sent.value),
            (TransactionType::Transfer, TransactionDirection::Outgoing, recipient, BigUint::from(86_000_000u32))
        );

        let own_party_receipt = TransactionReceipt {
            logs: vec![event.clone(), Log::mock_erc20_transfer(usdc, entry_point, &transaction.from, 86_000_000), event],
            ..receipt
        };
        let own_party = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &own_party_receipt, &BigUint::from(1_796_080_451u64)).unwrap();
        assert_eq!(own_party.metadata, None);
    }

    #[test]
    fn test_solver_settlement_shows_trader_swap() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/cow_settlement_transaction.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/cow_settlement_receipt.json"));
        let trader = vec!["0x98ac5b90e4562baee0ed3989fc587dfe3ca7d9b5".to_string()];
        let settlement = "0x9008D19f58AAbD9eD0D60971565AA8510560ab41";

        let settled = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &receipt, &BigUint::from(1_796_100_000u64)).unwrap();
        assert_eq!(settled.transaction_type, TransactionType::SmartContractCall);
        let swap = settled.finalize(trader.clone());
        assert_eq!(
            (swap.swap_metadata(), swap.transaction_type, swap.from.as_str(), swap.to.as_str()),
            (
                Some(TransactionSwapMetadata::from_provider_id(
                    ETHEREUM_USDT_ASSET_ID.clone(),
                    BigUint::from(250_000_000u32),
                    ETHEREUM_USDC_ASSET_ID.clone(),
                    BigUint::from(249_782_167u32),
                    None
                )),
                TransactionType::Swap,
                "0x98AC5b90e4562baEE0ED3989fc587dFe3cA7d9b5",
                "0x98AC5b90e4562baEE0ED3989fc587dFe3cA7d9b5"
            )
        );

        let mut sold_for_eth_receipt = receipt;
        sold_for_eth_receipt.logs.pop();
        let sold_for_eth = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &sold_for_eth_receipt, &BigUint::from(1_796_100_000u64)).unwrap();
        let sent = sold_for_eth.finalize(trader);
        assert_eq!(
            (sent.transaction_type, sent.direction, sent.asset_id, sent.to.as_str(), sent.value),
            (TransactionType::Transfer, TransactionDirection::Outgoing, ETHEREUM_USDT_ASSET_ID.clone(), settlement, BigUint::from(250_000_000u32))
        );
    }

    #[test]
    fn test_native_transfer_high_gas_limit() {
        let transaction = serde_json::from_value::<JsonRpcResult<Transaction>>(serde_json::from_str(include_str!("../../testdata/transfer_high_gas_limit.json")).unwrap())
            .unwrap()
            .result;
        let transaction_receipt = serde_json::from_value::<JsonRpcResult<TransactionReceipt>>(serde_json::from_str(include_str!("../../testdata/transfer_high_gas_limit_receipt.json")).unwrap())
            .unwrap()
            .result;

        let result = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &transaction_receipt, &BigUint::from(1735671600u64));

        assert!(result.is_some());
        let mapped = result.unwrap();
        assert_eq!(mapped.transaction_type, TransactionType::Transfer);
        assert_eq!(mapped.asset_id, AssetId::from_chain(Chain::Ethereum));
        assert_eq!(mapped.from, "0x8D25Fb438C6efCD08679ffA82766869B50E24608");
        assert_eq!(mapped.to, "0x0700572b54ccA24Dad0eD4Cdad2c3d3ab6dB652a");
        assert_eq!(mapped.value, BigUint::from(2739900000000000000u64));
        assert_eq!(mapped.id.to_string(), "ethereum_0x0c0626172dbba6984a2e95b3abf1caba39cf11d3c9bc99d7de9ac814671c0cb1");
    }

    #[test]
    fn test_polygon_native_transfer_with_system_logs() {
        let transaction = Transaction {
            hash: "0xc56cc9636631087a3595310f2b6b5713e2633921a12a444ee744ac94f2e26343".to_string(),
            from: "0x9810762578accf1f314320cca5b72506ae7d7630".to_string(),
            gas: 30_000,
            gas_price: None,
            input: INPUT_0X.to_string(),
            to: Some("0xf170892b35fe3d17c75e066fbeb37a73d5b7e5d6".to_string()),
            value: BigUint::from(44_665_000_000_000_000_000u128),
            calls: None,
        };
        let receipt = TransactionReceipt {
            gas_used: BigUint::from(21_000u64),
            effective_gas_price: Some(BigUint::from(610_596_383_502u64)),
            l1_fee: None,
            logs: vec![Log {
                address: "0x0000000000000000000000000000000000001010".to_string(),
                topics: vec!["0xe6497e3ee548a3372136af2fcb0696db31fc6cf20260707645068bd3fe97f3c4".to_string()],
                data: "0x".to_string(),
                transaction_hash: Some(transaction.hash.clone()),
            }],
            status: Some("0x1".to_string()),
            block_hash: "0x270bff304e402943393102149e5034d2a4771ecb7a217b3cb526ebf44bdfa0fa".to_string(),
            block_number: 87_308_906,
            fee_token: None,
        };

        let mapped_transaction = EthereumMapper::map_transaction(Chain::Polygon, &transaction, &receipt, &BigUint::from(1_779_530_294u64)).unwrap();

        assert_eq!(mapped_transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(mapped_transaction.asset_id, AssetId::from_chain(Chain::Polygon));
        assert_eq!(mapped_transaction.from, "0x9810762578aCCF1F314320CCa5B72506aE7D7630");
        assert_eq!(mapped_transaction.to, "0xF170892B35FE3d17c75E066FbeB37a73D5b7e5d6");
        assert_eq!(mapped_transaction.value, BigUint::parse_bytes(b"44665000000000000000", 10).unwrap());
    }

    #[test]
    fn test_arbitrum_native_self_transfer_with_l1_gas() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/arbitrum_native_self_transfer_transaction.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/arbitrum_native_self_transfer_receipt.json"));

        let mapped_transaction = EthereumMapper::map_transaction(Chain::Arbitrum, &transaction, &receipt, &BigUint::from(1746499794u64)).unwrap();

        assert_eq!(mapped_transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(mapped_transaction.asset_id, AssetId::from_chain(Chain::Arbitrum));
        assert_eq!(mapped_transaction.from, "0x951454CaD517FcB54a5A60f20C934Df90966b2a7");
        assert_eq!(mapped_transaction.to, "0x951454CaD517FcB54a5A60f20C934Df90966b2a7");
        assert_eq!(mapped_transaction.value, BigUint::from(0u64));
    }

    #[test]
    fn test_zero_value_empty_transaction_to_different_address_is_not_transfer() {
        let transaction = Transaction {
            hash: "0xabc123".to_string(),
            from: "0xf1a3687303606a6fd48179ce503164cdcbabeab6".to_string(),
            gas: 50000,
            gas_price: None,
            input: INPUT_0X.to_string(),
            to: Some("0x0700572b54cca24dad0ed4cdad2c3d3ab6db652a".to_string()),
            value: BigUint::from(0u8),
            calls: None,
        };
        let receipt = TransactionReceipt {
            gas_used: BigUint::from(21442u64),
            effective_gas_price: Some(BigUint::from(5_000_000_000u64)),
            ..TransactionReceipt::mock()
        };

        assert_eq!(EthereumMapper::map_transaction(Chain::Arbitrum, &transaction, &receipt, &BigUint::from(1735671600u64)), None);
    }

    #[test]
    fn test_erc20_approve() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/approve.json"));
        let mut receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/approve_receipt.json"));

        let result = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();
        assert_eq!(result.transaction_type, TransactionType::TokenApproval);
        assert_eq!(result.asset_id, ETHEREUM_DAI_ASSET_ID.clone());
        assert_eq!(result.from, "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4");
        assert_eq!(result.to, UNISWAP_PERMIT2_CONTRACT);
        assert_eq!(result.value, BigUint::parse_bytes(b"115792089237316195423570985008687907853269984665640564039457584007913129639935", 10).unwrap());

        receipt.logs.push(Log {
            address: "0x0000000000000000000000000000000000001010".to_string(),
            topics: vec!["0x4dfe1bbbcf077ddc3e01291eea2d5c70c2b422b415d95645b9adcfd678cb1d63".to_string()],
            data: "0x".to_string(),
            transaction_hash: None,
        });

        let result = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();
        assert_eq!(result.transaction_type, TransactionType::TokenApproval);
        assert_eq!(result.asset_id, ETHEREUM_DAI_ASSET_ID.clone());
        assert_eq!(result.from, "0xBA4D1d35bCe0e8F28E5a3403e7a0b996c5d50AC4");
        assert_eq!(result.to, UNISWAP_PERMIT2_CONTRACT);
        assert_eq!(result.value, BigUint::parse_bytes(b"115792089237316195423570985008687907853269984665640564039457584007913129639935", 10).unwrap());
    }

    #[test]
    fn test_mayan_native_swap() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/mayan_native_swap_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/mayan_native_swap_tx_receipt.json"));

        let mapped = EthereumMapper::map_transaction(Chain::Polygon, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(mapped.asset_id, AssetId::from_chain(Chain::Polygon));
        assert_eq!(mapped.from, "0x551Ac3629eC87F3957b1074FaF48d22A5a26ecec");
        assert_eq!(mapped.to, "0x337685fdaB40D39bd02028545a4FfA7D287cC3E2");
        assert_eq!(mapped.value, BigUint::parse_bytes(b"124798001816181500204", 10).unwrap());
    }

    #[test]
    fn test_mayan_token_swap() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/mayan_token_swap_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/mayan_token_swap_tx_receipt.json"));

        let mapped = EthereumMapper::map_transaction(Chain::Polygon, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::SmartContractCall);
        assert_eq!(mapped.asset_id, AssetId::from_chain(Chain::Polygon));
        assert_eq!(mapped.from, "0x0DC153E9225a0d74460d806C08c961a3EC0ef17D");
        assert_eq!(mapped.to, "0x337685fdaB40D39bd02028545a4FfA7D287cC3E2");
        assert_eq!(mapped.value, BigUint::from(0u64));
    }

    #[test]
    fn test_native_transfer_with_memo() {
        let memo = "=:LTC.LTC:ltc1qexample";
        let input = format!("0x{}", hex::encode(memo));

        let transaction = Transaction {
            hash: "0xabc123".to_string(),
            from: "0xf1a3687303606a6fd48179ce503164cdcbabeab6".to_string(),
            to: Some("0x0700572b54cca24dad0ed4cdad2c3d3ab6db652a".to_string()),
            value: BigUint::from(1_000_000_000_000_000_000u64),
            gas: 50000,
            gas_price: None,
            input: input.clone(),
            calls: None,
        };

        let receipt = TransactionReceipt {
            gas_used: BigUint::from(21880u32),
            effective_gas_price: Some(BigUint::from(5_000_000_000u64)),
            ..TransactionReceipt::mock()
        };
        let contract_call_receipt = TransactionReceipt {
            gas_used: BigUint::from(22497u32),
            ..receipt.clone()
        };

        let mapped = EthereumMapper::map_transaction(Chain::SmartChain, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();
        let contract_call = EthereumMapper::map_transaction(Chain::SmartChain, &transaction, &contract_call_receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::Transfer);
        assert_eq!(mapped.asset_id, AssetId::from_chain(Chain::SmartChain));
        assert_eq!(mapped.memo, Some(memo.to_string()));
        assert_eq!(mapped.data, Some(input));
        assert_eq!(contract_call.transaction_type, TransactionType::SmartContractCall);
    }

    #[test]
    fn test_claim_rewards_erc20_transfer() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/claim_rewards_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/claim_rewards_receipt.json"));

        let mapped = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::Transfer);
        assert_eq!(mapped.asset_id, ETHEREUM_USDC_ASSET_ID.clone());
        assert_eq!(mapped.from, "0x34DeFF97889f3A6A483E3b9255cAFCB9a6e03588");
        assert_eq!(mapped.to, "0x0533d3A18D3f812eCFcC838B59B34fEc4d18E4AC");
        assert_eq!(mapped.value, BigUint::from(3900075892u64));
    }

    #[test]
    fn test_yo_deposit() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/yo_deposit_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/yo_deposit_receipt.json"));

        let mapped = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::EarnDeposit);
        assert_eq!(mapped.asset_id, ETHEREUM_USDT_ASSET_ID.clone());
        assert_eq!(mapped.from, "0x8d7460E51bCf4eD26877cb77E56f3ce7E9f5EB8F");
        assert_eq!(mapped.to, ETHEREUM_YO_PROTOCOL_CONTRACT);
        assert_eq!(mapped.value, BigUint::from(1466009u64));
    }

    #[test]
    fn test_yo_withdraw() {
        let transaction = load_json_rpc_result::<Transaction>(include_str!("../../testdata/yo_withdraw_tx.json"));
        let receipt = load_json_rpc_result::<TransactionReceipt>(include_str!("../../testdata/yo_withdraw_receipt.json"));

        let mapped = EthereumMapper::map_transaction(Chain::Ethereum, &transaction, &receipt, &BigUint::from(1735671600u64)).unwrap();

        assert_eq!(mapped.transaction_type, TransactionType::EarnWithdraw);
        assert_eq!(mapped.asset_id, ETHEREUM_USDT_ASSET_ID.clone());
        assert_eq!(mapped.from, "0x8d7460E51bCf4eD26877cb77E56f3ce7E9f5EB8F");
        assert_eq!(mapped.to, ETHEREUM_YO_PROTOCOL_CONTRACT);
        assert_eq!(mapped.value, BigUint::from(1466126u64));
    }
}
