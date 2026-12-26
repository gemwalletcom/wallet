use crate::address::{Address, hex_to_base64_address};
use crate::constants::FAILED_OPERATION_OPCODES;
use crate::models::transaction_request::{MessageBody, SwapRequest};
use crate::models::{
    BroadcastTransaction, JettonSwapDetails, JettonTransferDetails, NftTransferDetails, OutMessage, STONFI_PAY_VAULT_V2, StonfiPayVault, TOKEN_TYPE_JETTON_WALLET, TRACE_ACTION_JETTON_SWAP, TRACE_ACTION_JETTON_TRANSFER,
    TRACE_ACTION_NFT_TRANSFER, TRACE_ACTION_TON_TRANSFER, TonTransferDetails, Trace, TraceAction, TraceResponse, TransactionDescription, TransactionMessage,
};
use crate::provider::token_mapper::map_jetton_asset_id;
use gem_encoding::decode_base64;
use num_bigint::BigUint;
use primitives::hex;
use primitives::transaction_metadata_types::{TransactionAssetTransfer, TransactionAssetTransfersMetadata};
use primitives::{AssetId, NFTAssetId, OptionStringExt, Transaction, TransactionNFTTransferMetadata, TransactionState, TransactionSwapMetadata, TransactionSwapReferralFee, TransactionType, chain::Chain, swap::TON_REFERRAL_ADDRESS};
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::error::Error;

pub fn map_transaction_broadcast(broadcast_result: BroadcastTransaction) -> Result<String, Box<dyn Error + Sync + Send>> {
    let hash_bytes = decode_base64(&broadcast_result.message_hash)?;
    Ok(hex::encode(hash_bytes))
}

pub(crate) fn map_transaction_state(transaction: &TransactionMessage) -> TransactionState {
    if transaction.description.as_ref().is_some_and(TransactionDescription::fails) {
        return TransactionState::Failed;
    }

    if transaction.out_msgs.is_empty() {
        return TransactionState::Failed;
    }

    if let Some(in_msg) = &transaction.in_msg
        && let Some(opcode) = &in_msg.opcode
        && FAILED_OPERATION_OPCODES.contains(&opcode.as_str())
    {
        return TransactionState::Reverted;
    }

    TransactionState::Confirmed
}

pub(crate) fn base64_hash_to_hex(base64_hash: &str) -> Option<String> {
    decode_base64(base64_hash).ok().map(hex::encode)
}

pub fn map_trace_transactions(response: TraceResponse) -> Vec<Transaction> {
    response.traces.iter().filter_map(|trace| map_root_trace_transaction(trace, response.metadata.as_ref())).collect()
}

struct TransferDetails {
    asset_id: AssetId,
    from: String,
    to: String,
    value: BigUint,
    transaction_type: TransactionType,
    memo: Option<String>,
    metadata: Option<serde_json::Value>,
    contract: Option<String>,
}

impl TransferDetails {
    fn transfer(transfer: TransactionAssetTransfer, memo: Option<String>, metadata: Option<serde_json::Value>) -> Self {
        Self {
            asset_id: transfer.asset_id,
            from: transfer.from,
            to: transfer.to,
            value: transfer.value,
            transaction_type: TransactionType::Transfer,
            memo,
            metadata,
            contract: None,
        }
    }

    fn swap(trace: &Trace, sender: String, contract: Option<String>, mut metadata: TransactionSwapMetadata) -> Option<Self> {
        let referral_fee = map_referral_fee(trace, &sender, &metadata.to_asset);
        if let Some(fee) = referral_fee.as_ref().filter(|fee| fee.asset_id == metadata.from_asset) {
            metadata.from_value += &fee.value;
        }
        Some(Self {
            asset_id: metadata.from_asset.clone(),
            from: sender.clone(),
            to: sender,
            value: metadata.from_value.clone(),
            transaction_type: TransactionType::Swap,
            memo: None,
            metadata: Some(serde_json::to_value(metadata.with_referral_fee(referral_fee)).ok()?),
            contract,
        })
    }
}

fn map_root_trace_transaction(trace: &Trace, metadata: Option<&Value>) -> Option<Transaction> {
    let root = trace.root_transaction()?;
    let state = trace.state().unwrap_or_else(|| map_transaction_state(root));
    let failed_request = state.is_failed().then_some(root);

    let details = jetton_swap_details(trace, root)
        .or_else(|| failed_swap_details(trace, failed_request?, metadata))
        .or_else(|| nft_transfer_details(&trace.actions))
        .or_else(|| batch_transfer_details(&trace.actions))
        .or_else(|| jetton_transfer_details(&trace.actions))
        .or_else(|| failed_jetton_transfer_details(failed_request?, metadata))
        .or_else(|| simple_transfer_details(root))
        .or_else(|| ton_transfer_details(&trace.actions))?;

    build_transaction(root, state, details)
}

fn build_transaction(message: &TransactionMessage, state: TransactionState, details: TransferDetails) -> Option<Transaction> {
    let fee_asset_id = Chain::Ton.as_asset_id();
    let created_at = message.now;
    let hash = base64_hash_to_hex(&message.hash)?;

    Some(
        Transaction::new(
            hash,
            details.asset_id,
            details.from,
            details.to,
            details.contract,
            details.transaction_type,
            state,
            message.total_fees.clone(),
            fee_asset_id,
            details.value,
            details.memo,
            details.metadata,
            created_at,
        )
        .with_data(message_body_hash(message)),
    )
}

fn message_body_hash(message: &TransactionMessage) -> Option<String> {
    match message.out_msgs.as_slice() {
        [out_message] => base64_hash_to_hex(out_message.message_content.as_ref()?.hash.as_deref()?),
        _ => None,
    }
}

fn successful_actions<'a>(actions: &'a [TraceAction], action_type: &'a str) -> impl Iterator<Item = &'a TraceAction> {
    actions.iter().filter(move |action| action.action_type.as_deref() == Some(action_type) && action.success == Some(true))
}

fn find_action<'a>(actions: &'a [TraceAction], action_type: &'a str) -> Option<&'a TraceAction> {
    successful_actions(actions, action_type).next()
}

fn action_details<T: DeserializeOwned>(action: &TraceAction) -> Option<T> {
    serde_json::from_value(action.details.clone()?).ok()
}

fn jetton_asset_transfer(details: &JettonTransferDetails) -> Option<TransactionAssetTransfer> {
    Some(TransactionAssetTransfer {
        asset_id: AssetId::from_token(Chain::Ton, &hex_to_base64_address(&details.asset)?),
        from: parse_address(&details.sender)?,
        to: parse_address(&details.receiver)?,
        value: details.amount.clone(),
    })
}

fn ton_asset_transfer(details: &TonTransferDetails) -> Option<TransactionAssetTransfer> {
    Some(TransactionAssetTransfer {
        asset_id: Chain::Ton.as_asset_id(),
        from: parse_address(&details.source)?,
        to: parse_address(&details.destination)?,
        value: details.value.clone(),
    })
}

fn batch_transfer_details(actions: &[TraceAction]) -> Option<TransferDetails> {
    let asset_transfers = successful_actions(actions, TRACE_ACTION_JETTON_TRANSFER)
        .map(|action| jetton_asset_transfer(&action_details(action)?))
        .chain(successful_actions(actions, TRACE_ACTION_TON_TRANSFER).map(|action| ton_asset_transfer(&action_details(action)?)))
        .collect::<Option<Vec<_>>>()?;
    let first = asset_transfers.first()?;
    let is_batch = asset_transfers.len() > 1 && asset_transfers.iter().all(|transfer| transfer.asset_id == first.asset_id && transfer.from == first.from);
    if !is_batch {
        return None;
    }
    let (transfer, metadata) = TransactionAssetTransfersMetadata::first_with_metadata(asset_transfers)?;
    Some(TransferDetails::transfer(transfer, None, metadata))
}

fn jetton_transfer_details(actions: &[TraceAction]) -> Option<TransferDetails> {
    let details: JettonTransferDetails = action_details(find_action(actions, TRACE_ACTION_JETTON_TRANSFER)?)?;
    Some(TransferDetails::transfer(jetton_asset_transfer(&details)?, details.comment.non_empty(), None))
}

fn ton_transfer_details(actions: &[TraceAction]) -> Option<TransferDetails> {
    let [action] = successful_actions(actions, TRACE_ACTION_TON_TRANSFER).collect::<Vec<_>>()[..] else {
        return None;
    };
    let details: TonTransferDetails = action_details(action)?;
    let memo = details.comment.clone().filter(|_| !details.encrypted).non_empty();
    Some(TransferDetails::transfer(ton_asset_transfer(&details)?, memo, None))
}

fn nft_transfer_details(actions: &[TraceAction]) -> Option<TransferDetails> {
    let details: NftTransferDetails = action_details(find_action(actions, TRACE_ACTION_NFT_TRANSFER)?)?;
    let collection = details.nft_collection.encode_bounceable();
    let item = details.nft_item.encode_bounceable();
    let metadata = TransactionNFTTransferMetadata::from_asset_id(NFTAssetId::new(Chain::Ton, &collection, &item));
    let metadata_value = serde_json::to_value(metadata).ok()?;

    Some(TransferDetails {
        asset_id: AssetId::from_chain(Chain::Ton),
        from: details.old_owner.encode_non_bounceable(),
        to: details.new_owner.encode_non_bounceable(),
        value: BigUint::from(0u32),
        transaction_type: TransactionType::TransferNFT,
        memo: details.comment.non_empty(),
        metadata: Some(metadata_value),
        contract: None,
    })
}

fn jetton_swap_details(trace: &Trace, root: &TransactionMessage) -> Option<TransferDetails> {
    let swap: JettonSwapDetails = action_details(find_action(&trace.actions, TRACE_ACTION_JETTON_SWAP)?)?;
    let metadata = TransactionSwapMetadata::from_provider_id(
        ton_asset_id(swap.asset_in.as_deref())?,
        swap.dex_incoming_transfer.amount.clone(),
        ton_asset_id(swap.asset_out.as_deref())?,
        swap.dex_outgoing_transfer.amount.clone(),
        swap.provider(),
    );
    TransferDetails::swap(trace, parse_address(&swap.sender)?, called_contract(root), metadata)
}

fn failed_swap_details(trace: &Trace, root: &TransactionMessage, metadata: Option<&Value>) -> Option<TransferDetails> {
    let account = &root.in_msg.as_ref()?.destination;
    let actions = trace
        .actions
        .iter()
        .filter(|action| action.action_type.as_deref() == Some(TRACE_ACTION_JETTON_SWAP) && action.success == Some(false))
        .filter_map(action_details::<JettonSwapDetails>)
        .filter(|swap| &swap.sender == account)
        .collect::<Vec<_>>();
    let requests = root.out_msgs.iter().filter_map(|message| Some((message, message_body(message)?.swap_request()?))).collect::<Vec<_>>();

    match requests.as_slice() {
        [] if actions.is_empty() => None,
        [] => failed_call_details(called_message(root)?, metadata),
        [(message, request)] => requested_swap_metadata(request, &actions)
            .and_then(|swap| TransferDetails::swap(trace, parse_address(account)?, hex_to_base64_address(message.destination.as_deref()?), swap))
            .or_else(|| failed_call_details(message, metadata)),
        [(message, _), ..] => failed_call_details(message, metadata),
    }
}

fn requested_swap_metadata(request: &SwapRequest, actions: &[JettonSwapDetails]) -> Option<TransactionSwapMetadata> {
    let swap = actions.first()?;
    let is_same_pair = actions.iter().all(|action| (&action.asset_in, &action.asset_out) == (&swap.asset_in, &swap.asset_out));
    let (from_asset, to_asset) = (ton_asset_id(swap.asset_in.as_deref())?, ton_asset_id(swap.asset_out.as_deref())?);
    if request.is_multi_hop || !is_same_pair || from_asset == to_asset {
        return None;
    }
    Some(TransactionSwapMetadata::from_provider_id(from_asset, request.value.clone(), to_asset, request.min_out.clone(), swap.provider()))
}

fn failed_jetton_transfer_details(root: &TransactionMessage, metadata: Option<&Value>) -> Option<TransferDetails> {
    let message = called_message(root)?;
    let MessageBody::JettonTransfer { forward_payload, .. } = message_body(message)? else {
        return None;
    };
    match requested_jetton_transfer(message, metadata) {
        Some(transfer) => Some(TransferDetails::transfer(transfer, forward_payload.comment(), None)),
        None => failed_call_details(message, metadata),
    }
}

fn failed_call_details(message: &OutMessage, metadata: Option<&Value>) -> Option<TransferDetails> {
    let transfer = requested_jetton_transfer(message, metadata).or_else(|| {
        Some(TransactionAssetTransfer {
            asset_id: Chain::Ton.as_asset_id(),
            from: parse_address(&message.source)?,
            to: parse_address(message.destination.as_deref()?)?,
            value: message.value.clone()?,
        })
    })?;
    Some(TransferDetails {
        transaction_type: TransactionType::SmartContractCall,
        contract: hex_to_base64_address(message.destination.as_deref()?),
        ..TransferDetails::transfer(transfer, None, None)
    })
}

fn requested_jetton_transfer(message: &OutMessage, metadata: Option<&Value>) -> Option<TransactionAssetTransfer> {
    let MessageBody::JettonTransfer { amount, destination, .. } = message_body(message)? else {
        return None;
    };
    let wallet = &metadata?[message.destination.as_deref()?];
    let token = wallet["token_info"].as_array()?.iter().find(|token| token["valid"] == true && token["type"] == TOKEN_TYPE_JETTON_WALLET)?;
    Some(TransactionAssetTransfer {
        asset_id: ton_asset_id(Some(token["extra"]["jetton"].as_str()?))?,
        from: parse_address(&message.source)?,
        to: parse_address(&destination.raw())?,
        value: amount.value,
    })
}

fn message_body(message: &OutMessage) -> Option<MessageBody> {
    message.message_content.as_ref()?.decode()
}

fn called_message(root: &TransactionMessage) -> Option<&OutMessage> {
    match root.out_msgs.iter().filter(|message| message.destination.is_some()).collect::<Vec<_>>().as_slice() {
        [message] => Some(message),
        _ => None,
    }
}

fn called_contract(root: &TransactionMessage) -> Option<String> {
    match root.out_msgs.as_slice() {
        [message] => hex_to_base64_address(message.destination.as_deref()?),
        _ => None,
    }
}

fn map_referral_fee(trace: &Trace, sender: &str, to_asset: &AssetId) -> Option<TransactionSwapReferralFee> {
    if sender == TON_REFERRAL_ADDRESS {
        return None;
    }
    trace.actions.iter().find_map(referral_fee_transfer).or_else(|| stonfi_vault_referral_fee(trace, to_asset))
}

fn stonfi_vault_referral_fee(trace: &Trace, asset_id: &AssetId) -> Option<TransactionSwapReferralFee> {
    trace.transactions.values().find_map(|transaction| {
        let vault: StonfiPayVault = transaction.in_msg.as_ref()?.message_content.as_ref()?.decode()?;
        let is_referral = vault.body_type == STONFI_PAY_VAULT_V2 && parse_address(&vault.owner.raw()).as_deref() == Some(TON_REFERRAL_ADDRESS);
        is_referral.then(|| TransactionSwapReferralFee {
            asset_id: asset_id.clone(),
            value: vault.amount(),
        })
    })
}

fn referral_fee_transfer(action: &TraceAction) -> Option<TransactionSwapReferralFee> {
    let (receiver, asset_id, value) = match action.action_type.as_deref()? {
        TRACE_ACTION_JETTON_TRANSFER => {
            let transfer: JettonTransferDetails = action_details(action)?;
            (transfer.receiver, ton_asset_id(Some(&transfer.asset))?, transfer.amount)
        }
        TRACE_ACTION_TON_TRANSFER => {
            let transfer: TonTransferDetails = action_details(action)?;
            (transfer.destination, AssetId::from_chain(Chain::Ton), transfer.value)
        }
        _ => return None,
    };
    match parse_address(&receiver).as_deref() {
        Some(TON_REFERRAL_ADDRESS) => Some(TransactionSwapReferralFee { asset_id, value }),
        _ => None,
    }
}

fn ton_asset_id(raw_address: Option<&str>) -> Option<AssetId> {
    match raw_address {
        None => Some(AssetId::from_chain(Chain::Ton)),
        Some(hex_address) => Address::try_parse_hex(hex_address).map(|address| map_jetton_asset_id(&address)),
    }
}

fn simple_transfer_details(message: &TransactionMessage) -> Option<TransferDetails> {
    let asset_id = Chain::Ton.as_asset_id();

    if message.out_msgs.len() == 1 && is_simple_transfer(message.out_msgs.first()?) {
        let out_message = message.out_msgs.first()?;
        let to = parse_address(out_message.destination.as_deref()?)?;
        return Some(TransferDetails {
            asset_id,
            from: parse_address(&out_message.source)?,
            to,
            value: out_message.value.clone().unwrap_or_else(|| BigUint::from(0u32)),
            transaction_type: TransactionType::Transfer,
            memo: extract_memo(out_message),
            metadata: None,
            contract: None,
        });
    }

    if message.out_msgs.is_empty()
        && let Some(in_msg) = &message.in_msg
        && let (Some(value), Some(source)) = (&in_msg.value, &in_msg.source)
        && value > &BigUint::ZERO
    {
        return Some(TransferDetails {
            asset_id,
            from: parse_address(source)?,
            to: parse_address(&in_msg.destination)?,
            value: value.clone(),
            transaction_type: TransactionType::Transfer,
            memo: None,
            metadata: None,
            contract: None,
        });
    }

    None
}

fn parse_address(address: &str) -> Option<String> {
    Address::try_parse_hex(address).map(|a| a.encode_non_bounceable())
}

fn is_simple_transfer(out_message: &crate::models::OutMessage) -> bool {
    match &out_message.op_code {
        None => true,
        Some(op_code) => op_code == "0x00000000" || op_code == "0x0",
    }
}

fn extract_memo(message: &OutMessage) -> Option<String> {
    if let Some(comment) = &message.comment
        && !comment.is_empty()
    {
        return Some(comment.clone());
    }

    if let Some(decoded_body) = &message.decoded_body {
        if let Some(text) = &decoded_body.text
            && !text.is_empty()
        {
            return Some(text.clone());
        }
        if let Some(comment) = &decoded_body.comment
            && !comment.is_empty()
        {
            return Some(comment.clone());
        }
    }

    message.message_content.as_ref()?.text_comment().filter(|comment| !comment.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::address::base64_to_hex_address;
    use crate::models::MessageTransactions;
    use crate::provider::testkit::{FAILED_SWAP_ROOT_TRANSACTION_HEX_HASH, SUCCESS_SWAP_ROOT_TRANSACTION_HEX_HASH, TEST_TRANSACTION_ID};
    use primitives::SwapProvider;
    use primitives::testkit::signer_mock::TEST_TON_SENDER;
    use serde_json::{Map, json};

    const NFT_NEW_OWNER: &str = "UQDSkZZueXRl0lUk4hagLa8KrJzZbmtTE_RPZwTDSIw32WNH";

    #[test]
    fn test_map_trace_transactions_nested_text_comment() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/nested_text_comment_trace.json")).unwrap();
        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.hash(), "f6152989eea00764e68756b05564ba020e29dbb359586fe53996a58343739f73");
        assert_eq!(transaction.value, BigUint::from(1_040_000_000u64));
        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.memo, None);
    }

    #[test]
    fn test_map_trace_transactions_text_comment() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/relay_deposit_trace.json")).unwrap();
        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.hash(), "168c4f4703583ae555644483b2f0f683a8992efc35ee9b39e8afd9102648626e");
        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.to, "UQCrdGsDTqA2t6xRR4N6V4J705F7w_VQbUdHnofsh-8lVN4p");
        assert_eq!(transaction.memo.as_deref(), Some("0xeb4619e5298ef118f4d60b30c18d95921820b29c54fffcb5e30f225ddd4c4afc"));
    }

    #[test]
    fn test_map_trace_transactions_dust_to_native_ton() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/jetton_swap_dust_ton_trace.json")).unwrap();
        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        let dust = AssetId::from_token(Chain::Ton, "EQBlqsm144Dq6SjbPI4jjZvA1hqTIP3CvHovbIfW_t-SCALE");
        assert_eq!(transaction.hash(), "ff12c5cab57bb02a23092d2ebb6b7319cd73f2cbc7329fff5cbc4810894159ef");
        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.contract.as_deref(), Some("EQBYfhBjooQouK1CbAECLLYSLET-_yaFw7uXhDj6TZe-KRLU"));
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.asset_id, dust);
        assert_eq!(transaction.value, BigUint::from(2263786603u64));
        assert_eq!(
            transaction.swap_metadata().unwrap(),
            TransactionSwapMetadata::from_provider_id(dust, BigUint::from(2263786603u64), Chain::Ton.as_asset_id(), BigUint::from(726191509u64), Some("stonfi_v2".to_string())).with_referral_fee(Some(TransactionSwapReferralFee {
                asset_id: Chain::Ton.as_asset_id(),
                value: BigUint::from(727647u64),
            }))
        );
    }

    #[test]
    fn test_map_trace_transactions_proxy_ton_input() {
        let mut traces = TraceResponse::mock_jetton_swap();
        let details = traces.traces[0].actions[0].details.as_mut().unwrap();
        details["dex"] = json!("stonfi");
        details["asset_in"] = json!("0:8cdc1d7640ad5ee326527fc1ad0514f468b30dc84b0173f0e155f451b4e11f7c");

        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.asset_id, Chain::Ton.as_asset_id());
        assert_eq!(transaction.value, BigUint::from(1000000000u64));
        assert_eq!(
            transaction.swap_metadata().unwrap(),
            TransactionSwapMetadata::from_provider_id(
                Chain::Ton.as_asset_id(),
                BigUint::from(1000000000u64),
                AssetId::from_token(Chain::Ton, "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs"),
                BigUint::from(2436222u64),
                Some("stonfi_v2".to_string())
            )
        );
    }

    #[test]
    fn test_map_trace_transactions_stonfi_v2_vault_referral_fee() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/jetton_swap_stonfi_v2_referral_trace.json")).unwrap();
        let usdt = AssetId::from_token(Chain::Ton, "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs");

        let transactions = map_trace_transactions(traces);
        let metadata = transactions[0].swap_metadata().unwrap();

        assert_eq!(transactions[0].transaction_type, TransactionType::Swap);
        assert_eq!(
            metadata,
            TransactionSwapMetadata::from_provider_id(usdt, BigUint::from(1_000_000u64), Chain::Ton.as_asset_id(), BigUint::from(735_561_230u64), Some("stonfi_v2".to_string())).with_referral_fee(Some(TransactionSwapReferralFee {
                asset_id: Chain::Ton.as_asset_id(),
                value: BigUint::from(3_697_403u64),
            }))
        );
    }

    #[test]
    fn test_map_trace_transactions_dedust_ton_referral_fee() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/jetton_swap_dedust_trace.json")).unwrap();
        let swap = traces.traces[0].clone();
        let fee = TraceAction {
            success: Some(true),
            action_type: Some(TRACE_ACTION_TON_TRANSFER.to_string()),
            details: Some(json!({"source": swap.root_transaction().unwrap().out_msgs[0].source, "destination": base64_to_hex_address(TON_REFERRAL_ADDRESS).unwrap(), "value": "17456959"})),
        };
        let usdt = AssetId::from_token(Chain::Ton, "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs");

        let without_fee = map_trace_transactions(traces);
        let with_fee = map_trace_transactions(TraceResponse {
            traces: vec![Trace {
                actions: [swap.actions.clone(), vec![fee]].concat(),
                ..swap
            }],
            metadata: None,
        });

        assert_eq!(without_fee[0].transaction_type, TransactionType::Swap);
        assert_eq!(
            without_fee[0].swap_metadata().unwrap(),
            TransactionSwapMetadata::from_provider_id(Chain::Ton.as_asset_id(), BigUint::from(3473734802u64), usdt, BigUint::from(4748974u64), Some("dedust".to_string()))
        );
        assert_eq!(
            with_fee[0].swap_metadata().unwrap().referral_fee,
            Some(TransactionSwapReferralFee {
                asset_id: Chain::Ton.as_asset_id(),
                value: BigUint::from(17456959u64),
            })
        );
    }

    #[test]
    fn test_map_trace_transactions_dedust_from_value_includes_input_fee() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/jetton_swap_dedust_referral_fee_trace.json")).unwrap();
        let metadata = map_trace_transactions(traces)[0].swap_metadata().unwrap();

        assert_eq!(metadata.from_asset, Chain::Ton.as_asset_id());
        assert_eq!(metadata.from_value, BigUint::from(1_000_000_000u64));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionSwapReferralFee {
                asset_id: Chain::Ton.as_asset_id(),
                value: BigUint::from(5_000_000u64),
            })
        );
    }

    #[test]
    fn test_map_trace_transactions_proxy_ton_v2() {
        for (mut traces, field) in [(TraceResponse::mock_jetton_swap(), "asset_in"), (TraceResponse::mock_jetton_swap_from_jetton_transfer(), "asset_out")] {
            let expected = map_trace_transactions(traces.clone());
            traces.traces[0].actions[0].details.as_mut().unwrap()[field] = json!("0:671963027F7F85659AB55B821671688601CDCF1EE674FC7FBBB1A776A18D34A3");

            let transactions = map_trace_transactions(traces);

            assert_eq!(transactions.len(), 1);
            assert_eq!(transactions[0].asset_id, expected[0].asset_id);
            assert_eq!(transactions[0].value, expected[0].value);
            assert_eq!(transactions[0].metadata, expected[0].metadata);
        }
    }

    #[test]
    fn test_transaction_transfer_state_success() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_transfer_state_success.json")).unwrap();

        assert_eq!(transactions.transactions.len(), 1);
        let transaction = &transactions.transactions[0];
        let state = map_transaction_state(transaction);
        assert_eq!(state, TransactionState::Confirmed);
    }

    #[test]
    fn test_transaction_status_response_success() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_status_response.json")).unwrap();

        assert_eq!(transactions.transactions.len(), 1);
        let transaction = &transactions.transactions[0];
        assert_eq!(transaction.hash, TEST_TRANSACTION_ID);

        let state = map_transaction_state(transaction);
        assert_eq!(state, TransactionState::Confirmed);
    }

    #[test]
    fn test_jetton_transfer_failed() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_transfer_jetton_error.json")).unwrap();

        assert_eq!(transactions.transactions.len(), 1);
        let transaction = &transactions.transactions[0];
        assert_eq!(transaction.hash, "ZEC9rE/pUvEHGAJVzDn/6QdWevOOR4sA2dN4BaTA8hQ=");

        let state = map_transaction_state(transaction);
        assert_eq!(state, TransactionState::Reverted);
    }

    #[test]
    fn test_jetton_transfer_success() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_transfer_jetton_success.json")).unwrap();

        assert_eq!(transactions.transactions.len(), 1);
        let transaction = &transactions.transactions[0];
        assert_eq!(transaction.hash, "X2rQTJQF38kXLWdQL42pP8NKrd2X1YDyp5h7Erq7sBA=");

        let state = map_transaction_state(transaction);
        assert_eq!(state, TransactionState::Confirmed);
    }

    #[test]
    fn test_jetton_transfer_success_2() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_transfer_jetton_success_2.json")).unwrap();

        assert_eq!(transactions.transactions.len(), 1);
        let transaction = &transactions.transactions[0];
        assert_eq!(transaction.hash, "pI2WtPJ6516pwuNti1h+Hetg0NZ8C/kBOboRkayUKL8=");

        let state = map_transaction_state(transaction);
        assert_eq!(state, TransactionState::Confirmed);
    }

    #[test]
    fn test_swap_ton_jetton_success() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_swap_ton_jetton_success.json")).unwrap();

        assert_eq!(transactions.transactions.len(), 1);
        let transaction = &transactions.transactions[0];
        assert_eq!(transaction.hash, "wsQ2mvEWkMbw3QnyeBl85O+uuUsDNfuWJnc2mBh8lPg=");

        let state = map_transaction_state(transaction);
        assert_eq!(state, TransactionState::Confirmed);
    }

    #[test]
    fn test_swap_jetton_ton_success() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_swap_jetton_ton_success.json")).unwrap();

        assert_eq!(transactions.transactions.len(), 1);
        let transaction = &transactions.transactions[0];
        assert_eq!(transaction.hash, "psAXHb1HyvR53f9LHmOzQWohJu3tDRWbxvZbHB1B+iY=");

        let state = map_transaction_state(transaction);
        assert_eq!(state, TransactionState::Confirmed);
    }

    #[test]
    fn test_transaction_with_null_values() {
        let transaction: TransactionMessage = serde_json::from_str(include_str!("../../testdata/transaction_null_values.json")).unwrap();

        assert_eq!(transaction.hash, "MhO9bk6+qCMfveyGBQYvoklath4SA7F/LegdwACJAvg=");
        assert_eq!(transaction.out_msgs.len(), 2);

        assert_eq!(transaction.out_msgs[0].value, None);
        assert_eq!(transaction.out_msgs[0].destination, None);

        assert_eq!(transaction.out_msgs[1].value, Some(BigUint::from(137245095u64)));
    }

    #[test]
    fn test_map_trace_transactions_jetton_swap() {
        let traces = TraceResponse::mock_jetton_swap();
        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.contract.as_deref(), Some("EQCS4UEa5UaJLzOyyKieqQOQ2P9M-7kXpkO5HnP3Bv250cN3"));
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.from, "UQAzoUpalAaXnVm5MoiYWRZguLFzY0KxFjLv3MkRq5BXz3VV");
        assert_eq!(transaction.from, transaction.to);

        let swap = transaction.swap_metadata().unwrap();
        assert_eq!(swap.from_asset, AssetId::from_chain(Chain::Ton));
        assert_eq!(swap.from_value, BigUint::from(1000000000u64));
        assert_eq!(swap.to_asset.chain, Chain::Ton);
        assert!(swap.to_asset.token_id.is_some());
        assert_eq!(swap.to_value, BigUint::from(2436222u64));
        assert_eq!(swap.provider.as_deref(), Some("stonfi_v2"));
    }

    #[test]
    fn test_map_trace_transactions_jetton_swap_from_jetton_transfer() {
        let traces = TraceResponse::mock_jetton_swap_from_jetton_transfer();
        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.transaction_type, TransactionType::Swap);
        assert_eq!(transaction.contract.as_deref(), Some("EQAuaQQMX8BER-YJpXJ2LWfF7GVVvtXLs4o0w9Y-wDJuAMzF"));
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.from, "UQAzoUpalAaXnVm5MoiYWRZguLFzY0KxFjLv3MkRq5BXz3VV");
        assert_eq!(transaction.from, transaction.to);
        assert_eq!(transaction.asset_id.chain, Chain::Ton);
        assert_eq!(transaction.asset_id.token_id.as_deref(), Some("EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs"));
        assert_eq!(transaction.value, BigUint::from(1000000u64));

        let swap = transaction.swap_metadata().unwrap();
        assert_eq!(swap.from_asset, AssetId::from_token(Chain::Ton, "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs"));
        assert_eq!(swap.from_value, BigUint::from(1000000u64));
        assert_eq!(swap.to_asset, AssetId::from_chain(Chain::Ton));
        assert_eq!(swap.to_value, BigUint::from(476299454u64));
        assert_eq!(swap.provider.as_deref(), Some("stonfi_v2"));
    }

    #[test]
    fn test_map_trace_transactions_jetton_transfer() {
        let traces = TraceResponse::mock_jetton_transfer();
        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];

        assert_eq!(transaction.transaction_type, TransactionType::Transfer);
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.from, "UQAzoUpalAaXnVm5MoiYWRZguLFzY0KxFjLv3MkRq5BXz3VV");
        assert_eq!(transaction.to, "UQDSkZZueXRl0lUk4hagLa8KrJzZbmtTE_RPZwTDSIw32WNH");
        assert_eq!(transaction.value, BigUint::from(120000u64));
        assert_eq!(transaction.asset_id.chain, Chain::Ton);
        assert_eq!(transaction.asset_id.token_id.as_deref(), Some("EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs"));
        assert_eq!(transaction.fee, BigUint::from(472458u64));
        assert_eq!(transaction.fee_asset_id, AssetId::from_chain(Chain::Ton));
        assert_eq!(transaction.memo, None);
    }

    fn trace_action(action_type: &str, details: Value) -> TraceAction {
        TraceAction {
            success: Some(true),
            action_type: Some(action_type.to_string()),
            details: Some(details),
        }
    }

    #[test]
    fn test_map_trace_transactions_ton_batch_transfer() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/ton_batch_transfer_trace.json")).unwrap();
        let transactions = map_trace_transactions(traces);
        let transaction = &transactions[0];
        let transfers = transaction.asset_transfers_metadata().unwrap().asset_transfers;
        let sender = parse_address("0:B7E809C4B47729A9BF86E739F0FAB28F7A5DE70A916A4A871DD525E35F4DAF24").unwrap();
        let last_recipient = parse_address("0:FEA9CC832A0FFD3FF9128D7EFBCC8B1D11F60484F5DD09E9751E9F504F6AA439").unwrap();

        assert_eq!(transactions.len(), 1);
        assert_eq!(
            (transaction.transaction_type.clone(), transaction.asset_id.clone(), transaction.memo.clone()),
            (TransactionType::Transfer, Chain::Ton.as_asset_id(), None)
        );
        assert_eq!((transaction.from.as_str(), transaction.value.clone()), (sender.as_str(), BigUint::from(10_928_304u64)));
        assert_eq!(transfers.len(), 12);
        assert!(transfers.iter().all(|transfer| transfer.from == sender));
        assert_eq!(transfers.iter().map(|transfer| &transfer.value).sum::<BigUint>(), BigUint::from(169_260_498u64));

        let recipient = transaction.finalize(vec![last_recipient]);
        assert_eq!((recipient.value, recipient.direction), (BigUint::from(34_747_799u64), primitives::TransactionDirection::Incoming));
    }

    #[test]
    fn test_map_trace_transactions_jetton_batch_transfer() {
        let mut traces = TraceResponse::mock_jetton_transfer();
        traces.traces[0].actions.push(trace_action(
            TRACE_ACTION_JETTON_TRANSFER,
            json!({
                "asset": "0:B113A994B5024A16719F69139328EB759596C38A25F59028B146FECDC3621DFE",
                "sender": "0:33A14A5A9406979D59B9328898591660B8B1736342B11632EFDCC911AB9057CF",
                "receiver": "0:B7E809C4B47729A9BF86E739F0FAB28F7A5DE70A916A4A871DD525E35F4DAF24",
                "amount": "80000",
            }),
        ));

        let transaction = &map_trace_transactions(traces)[0];
        let second_recipient = parse_address("0:B7E809C4B47729A9BF86E739F0FAB28F7A5DE70A916A4A871DD525E35F4DAF24").unwrap();
        let transfers = transaction.asset_transfers_metadata().unwrap().asset_transfers;

        assert_eq!(
            transfers.iter().map(|transfer| (transfer.to.as_str(), transfer.value.clone())).collect::<Vec<_>>(),
            [("UQDSkZZueXRl0lUk4hagLa8KrJzZbmtTE_RPZwTDSIw32WNH", 120_000u64), (second_recipient.as_str(), 80_000)].map(|(to, value)| (to, BigUint::from(value)))
        );
    }

    #[test]
    fn test_map_trace_transactions_jetton_transfer_with_ton_fee() {
        let mut traces = TraceResponse::mock_jetton_transfer();
        traces.traces[0].actions[0].details.as_mut().unwrap()["comment"] = json!("deposit 42");
        traces.traces[0].actions.push(trace_action(
            TRACE_ACTION_TON_TRANSFER,
            json!({
                "source": "0:33A14A5A9406979D59B9328898591660B8B1736342B11632EFDCC911AB9057CF",
                "destination": "0:B7E809C4B47729A9BF86E739F0FAB28F7A5DE70A916A4A871DD525E35F4DAF24",
                "value": "10000000",
            }),
        ));

        let transaction = &map_trace_transactions(traces)[0];

        assert_eq!((transaction.to.as_str(), transaction.value.clone()), ("UQDSkZZueXRl0lUk4hagLa8KrJzZbmtTE_RPZwTDSIw32WNH", BigUint::from(120_000u64)));
        assert_eq!((transaction.memo.as_deref(), transaction.metadata.clone()), (Some("deposit 42"), None));
    }

    #[test]
    fn test_map_trace_transactions_highload_wallet_transfer() {
        let sender = parse_address("0:D887D0E2D1C4FC4126E71C970D33AB1896940000EAE703BB1AB6CECC830777E3").unwrap();
        let recipient = parse_address("0:6735FBE7D588393FDFD3567F8527F4528A056DDBB6D5E0E1D498A0D6B709DEDA").unwrap();

        for (comment, encrypted, memo) in [(None, false, None), (Some("withdrawal 7"), false, Some("withdrawal 7")), (Some("c2VjcmV0"), true, None)] {
            let mut traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/ton_highload_transfer_trace.json")).unwrap();
            let details = traces.traces[0].actions[1].details.as_mut().unwrap();
            details["comment"] = json!(comment);
            details["encrypted"] = json!(encrypted);

            let transactions = map_trace_transactions(traces);

            assert_eq!(
                transactions
                    .iter()
                    .map(|transaction| (transaction.transaction_type.clone(), transaction.from.as_str(), transaction.to.as_str(), transaction.value.clone(), transaction.memo.as_deref()))
                    .collect::<Vec<_>>(),
                vec![(TransactionType::Transfer, sender.as_str(), recipient.as_str(), BigUint::from(401_408_700_000u64), memo)]
            );
            assert_eq!(transactions[0].hash(), base64_hash_to_hex("60zecIGtofz+508MGNzqTlXfro7taAUdXag69GiCjGw=").unwrap());
        }
    }

    #[test]
    fn test_map_trace_transactions_bridgers_jetton_deposit() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/bridgers_jetton_deposit_trace.json")).unwrap();
        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        assert_eq!(transactions[0].to, "UQCqTuPS-cMN9SSRhaFrwJOGL7dKkFF8C0a05g2WzI9uRMC4");
        assert_eq!(transactions[0].value, BigUint::from(16_000_000u64));
        assert_eq!(transactions[0].data.as_deref(), Some("e842f4b29b3b4862938f0000fa0d61a3f7654294416ed29a624d2c0e7a24350d"));
    }

    #[test]
    fn test_map_trace_transactions_nft_transfer() {
        let transactions: MessageTransactions = serde_json::from_str(include_str!("../../testdata/transaction_transfer_state_success.json")).unwrap();
        let root = transactions.transactions.first().unwrap().clone();
        let nft_asset_id = NFTAssetId::mock_ton();
        let traces = TraceResponse::mock(
            root,
            false,
            vec![TraceAction {
                success: Some(true),
                action_type: Some(TRACE_ACTION_NFT_TRANSFER.to_string()),
                details: Some(json!({
                    "nft_collection": base64_to_hex_address(&nft_asset_id.contract_address).unwrap(),
                    "nft_item": base64_to_hex_address(&nft_asset_id.token_id).unwrap(),
                    "old_owner": base64_to_hex_address(TEST_TON_SENDER).unwrap(),
                    "new_owner": base64_to_hex_address(NFT_NEW_OWNER).unwrap(),
                    "comment": "gift",
                })),
            }],
        );

        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.asset_id, AssetId::from_chain(Chain::Ton));
        assert_eq!(transaction.from, TEST_TON_SENDER);
        assert_eq!(transaction.to, NFT_NEW_OWNER);
        assert_eq!(transaction.value, BigUint::from(0u64));
        assert_eq!(transaction.memo.as_deref(), Some("gift"));
        assert_eq!(transaction.nft_asset_id(), Some(nft_asset_id));
    }

    #[test]
    fn test_map_trace_transactions_nft_transfer_real() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/nft_transfer_trace.json")).unwrap();

        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        let transaction = &transactions[0];
        assert_eq!(transaction.transaction_type, TransactionType::TransferNFT);
        assert_eq!(transaction.state, TransactionState::Confirmed);
        assert_eq!(transaction.asset_id, AssetId::from_chain(Chain::Ton));
        assert_eq!(transaction.value, BigUint::from(0u64));

        let nft_asset_id = transaction.nft_asset_id().expect("nft asset id");
        assert_eq!(nft_asset_id.chain, Chain::Ton);
        assert!(!nft_asset_id.contract_address.is_empty());
        assert!(!nft_asset_id.token_id.is_empty());
    }

    #[test]
    fn test_map_trace_transactions_by_block() {
        let traces = TraceResponse::mock_block_traces();

        assert_eq!(traces.traces.len(), 2);

        let transactions = map_trace_transactions(traces);
        let hashes = transactions.iter().map(Transaction::hash).collect::<Vec<_>>();

        assert_eq!(hashes, vec![SUCCESS_SWAP_ROOT_TRANSACTION_HEX_HASH, FAILED_SWAP_ROOT_TRANSACTION_HEX_HASH]);
        assert_eq!(transactions[0].state, TransactionState::Confirmed);
        assert_eq!(transactions[1].state, TransactionState::Reverted);
    }

    #[test]
    fn test_map_trace_transactions_by_block_unclassified() {
        let mut traces = TraceResponse::mock_block_traces();
        traces.traces.iter_mut().for_each(|trace| trace.actions.clear());

        let states = map_trace_transactions(traces).into_iter().map(|transaction| transaction.state).collect::<Vec<_>>();

        assert_eq!(states, vec![TransactionState::Confirmed, TransactionState::Pending]);
    }

    #[test]
    fn test_map_trace_transactions_without_transactions_order() {
        let message_transactions: Value = serde_json::from_str(include_str!("../../testdata/transaction_transfer_state_success.json")).unwrap();
        let root = message_transactions["transactions"][0].clone();
        let root_hash = root["hash"].as_str().unwrap().to_string();

        let mut transactions = Map::new();
        transactions.insert(root_hash, root);

        let mut trace = Map::new();
        trace.insert("is_incomplete".to_string(), json!(false));
        trace.insert("actions".to_string(), json!([]));
        trace.insert("transactions".to_string(), Value::Object(transactions));

        let mut response = Map::new();
        response.insert("traces".to_string(), Value::Array(vec![Value::Object(trace)]));

        let traces: TraceResponse = serde_json::from_value(Value::Object(response)).unwrap();

        assert_eq!(traces.traces[0].transactions_order, Vec::<String>::new());

        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 1);
        assert_eq!(transactions[0].hash(), "9ba7d317aaed24089e5cc3b0df4432294cb88ed485d202768cc2766432aec3e0");
        assert_eq!(transactions[0].state, TransactionState::Confirmed);
    }

    #[test]
    fn test_map_trace_transactions_skips_oversized_trace_without_transactions() {
        let traces: TraceResponse = serde_json::from_str(include_str!("../../testdata/oversized_trace_without_transactions.json")).unwrap();

        assert_eq!(traces.traces[0].transactions_order, Vec::<String>::new());
        assert_eq!(traces.traces[0].transactions.len(), 0);

        let transactions = map_trace_transactions(traces);

        assert_eq!(transactions.len(), 0);
    }

    const FAILED_STONFI_SWAP: &str = include_str!("../../testdata/jetton_swap_stonfi_v2_failed_trace.json");
    const FAILED_DEDUST_SWAP: &str = include_str!("../../testdata/jetton_swap_dedust_referral_fee_failed_trace.json");
    const FAILED_JETTON_TRANSFER: &str = include_str!("../../testdata/jetton_transfer_failed_trace.json");

    fn map_failed(response: &str) -> Transaction {
        let [transaction] = map_trace_transactions(serde_json::from_str(response).unwrap()).try_into().unwrap();
        assert_eq!(transaction.state, TransactionState::Reverted);
        transaction
    }

    fn edited(response: &str, edit: fn(&mut Value, &mut Value)) -> String {
        let mut response: Value = serde_json::from_str(response).unwrap();
        let trace = &mut response["traces"][0];
        let root = trace["transactions_order"][0].as_str().unwrap().to_string();
        let mut messages = trace["transactions"][&root]["out_msgs"].take();
        edit(&mut messages, &mut trace["actions"]);
        trace["transactions"][&root]["out_msgs"] = messages;
        response.to_string()
    }

    fn requested(transaction: &Transaction) -> (TransactionType, AssetId, BigUint, &str) {
        (transaction.transaction_type.clone(), transaction.asset_id.clone(), transaction.value.clone(), transaction.to.as_str())
    }

    #[test]
    fn test_map_trace_transactions_failed_swap() {
        let ton = Chain::Ton.as_asset_id();
        let usdt = AssetId::from_token(Chain::Ton, "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs");
        let fee = TransactionSwapReferralFee {
            asset_id: ton.clone(),
            value: BigUint::from(168_865_885u64),
        };
        for (response, metadata) in [
            (
                FAILED_STONFI_SWAP,
                TransactionSwapMetadata::new(ton.clone(), BigUint::from(761_432_436_852u64), usdt.clone(), BigUint::from(562_021_911u64), SwapProvider::StonfiV2),
            ),
            (
                include_str!("../../testdata/jetton_swap_stonfi_v1_failed_trace.json"),
                TransactionSwapMetadata::new(usdt.clone(), BigUint::from(1_202_369_930u64), ton.clone(), BigUint::from(1_625_816_224_295u64), SwapProvider::StonfiV2),
            ),
            (
                FAILED_DEDUST_SWAP,
                TransactionSwapMetadata::new(ton.clone(), BigUint::from(33_773_176_867u64), usdt.clone(), BigUint::from(33_582_184u64), SwapProvider::Dedust).with_referral_fee(Some(fee)),
            ),
        ] {
            let transaction = map_failed(response);

            assert_eq!(requested(&transaction), (TransactionType::Swap, metadata.from_asset.clone(), metadata.from_value.clone(), transaction.from.as_str()));
            assert_eq!(transaction.swap_metadata(), Some(metadata));
        }
    }

    #[test]
    fn test_map_trace_transactions_failed_swap_without_proven_assets() {
        let pton_wallet = parse_address("0:9220C181A6CFEACD11B7B8F62138DF1BB9CC82B6ED2661D2F5FAEE204B3EFB20").unwrap();
        let dedust_vault = parse_address("0:DAE153A74D894BBC32748198CD626E4F5DF4A69AD2FA56CE80FC2644B5708D20").unwrap();
        let ton_call = |value: u64, to| (TransactionType::SmartContractCall, Chain::Ton.as_asset_id(), BigUint::from(value), to);
        let stonfi_call = ton_call(761_742_436_898, pton_wallet.as_str());
        let dedust_call = ton_call(33_854_310_982, dedust_vault.as_str());
        let multi_hop = include_str!("../../testdata/jetton_swap_stonfi_v2_multi_hop_failed_trace.json");
        let multi_hop_call = (
            TransactionType::SmartContractCall,
            AssetId::from_token(Chain::Ton, "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs"),
            BigUint::from(21_628_991u64),
            "UQCiypoBWNIEPlarBp04UePyEj5zH0ZDHxuRNqJ1WQx3FHv7",
        );
        for (response, expected) in [
            (multi_hop.to_string(), multi_hop_call),
            (
                edited(FAILED_DEDUST_SWAP, |messages, _| messages[0]["message_content"]["decoded"]["@0"]["params"]["next"]["@type"] = json!("something_from_maybe")),
                dedust_call.clone(),
            ),
            (edited(FAILED_DEDUST_SWAP, |messages, _| messages[1] = messages[0].clone()), dedust_call),
            (edited(FAILED_STONFI_SWAP, |messages, _| messages[0]["message_content"] = Value::Null), stonfi_call.clone()),
            (edited(FAILED_STONFI_SWAP, |_, actions| actions[0]["type"] = json!("call_contract")), stonfi_call.clone()),
            (
                edited(FAILED_STONFI_SWAP, |_, actions| {
                    let details = &mut actions[0]["details"];
                    details["asset_out"] = details["asset_in"].clone();
                }),
                stonfi_call.clone(),
            ),
            (
                edited(FAILED_STONFI_SWAP, |_, actions| {
                    let mut action = actions[0].clone();
                    action["details"]["asset_out"] = action["details"]["sender"].clone();
                    actions.as_array_mut().unwrap().push(action);
                }),
                stonfi_call,
            ),
        ] {
            let transaction = map_failed(&response);

            assert_eq!(requested(&transaction), expected);
            assert_eq!(transaction.metadata, None);
        }
    }

    #[test]
    fn test_map_trace_transactions_failed_jetton_transfer() {
        let transaction = map_failed(FAILED_JETTON_TRANSFER);
        let with_comment = map_failed(&edited(FAILED_JETTON_TRANSFER, |messages, _| {
            messages[0]["message_content"]["decoded"]["forward_payload"]["value"] = json!({"@type": "text_comment", "text": "100277144"});
        }));
        let unknown_wallet = map_failed(&FAILED_JETTON_TRANSFER.replace(r#""valid": true"#, r#""valid": false"#));

        assert_eq!(
            requested(&transaction),
            (
                TransactionType::Transfer,
                AssetId::from_token(Chain::Ton, "EQCxE6mUtQJKFnGfaROTKOt1lZbDiiX1kCixRv7Nw2Id_sDs"),
                BigUint::from(7_650_000u64),
                "UQBLqBbqxV7ACcn0jzikEUny-zFIJ1krOu4DlgEgrcHNOE5b",
            )
        );
        assert_eq!((transaction.memo, with_comment.memo.as_deref()), (None, Some("100277144")));
        assert_eq!((unknown_wallet.transaction_type, unknown_wallet.asset_id), (TransactionType::SmartContractCall, Chain::Ton.as_asset_id()));
    }
}
