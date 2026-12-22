use alloy_sol_types::SolCall;
use num_bigint::BigUint;
use primitives::Chain;

use crate::approval::{ApprovalMethod, ApprovalRequest, ApprovalValue, NEVER_EXPIRES};
use gem_evm::{
    contracts::IERC20,
    eip712::{EIP712Field, EIP712Message, EIP712TypedValue, find_field_biguint, find_field_bool, find_field_string, find_field_struct},
    ethereum_address_checksum,
    permit2::IAllowanceTransfer,
    transaction::decode_nft_collection_approval_operator,
    uniswap::deployment::is_permit2_contract_by_chain,
};

pub(crate) fn decode_eip712_approval(chain: Chain, message: &EIP712Message) -> Option<ApprovalRequest> {
    let contract_address = message.domain.verifying_contract.clone()?;
    let method = ApprovalMethod::from_eip712(message)?;

    match method {
        ApprovalMethod::Permit => decode_permit_approval(chain, message, contract_address, method),
        ApprovalMethod::PermitSingle | ApprovalMethod::PermitBatch => decode_permit2_approval(chain, message, contract_address, method),
        ApprovalMethod::Approve | ApprovalMethod::SetApprovalForAll => None,
    }
}

pub(crate) fn decode_evm_approval(chain: Chain, calldata: &[u8], contract_address: &str) -> Option<ApprovalRequest> {
    if calldata.len() < 4 {
        return None;
    }

    if calldata.starts_with(&<IERC20::approveCall as SolCall>::SELECTOR)
        && let Ok(call) = <IERC20::approveCall as SolCall>::abi_decode(calldata)
    {
        return ApprovalRequest::erc20(chain, contract_address, format!("{:#x}", call.spender), call.value.to_string());
    }

    if calldata.starts_with(&<IERC20::increaseAllowanceCall as SolCall>::SELECTOR)
        && let Ok(call) = <IERC20::increaseAllowanceCall as SolCall>::abi_decode(calldata)
    {
        return ApprovalRequest::erc20(chain, contract_address, format!("{:#x}", call.spender), call.addedValue.to_string());
    }

    if calldata.starts_with(&<IERC20::increaseApprovalCall as SolCall>::SELECTOR)
        && let Ok(call) = <IERC20::increaseApprovalCall as SolCall>::abi_decode(calldata)
    {
        return ApprovalRequest::erc20(chain, contract_address, format!("{:#x}", call.spender), call.addedValue.to_string());
    }

    if calldata.starts_with(&<IAllowanceTransfer::approveCall as SolCall>::SELECTOR)
        && is_permit2_contract_by_chain(&chain, contract_address)
        && let Ok(call) = <IAllowanceTransfer::approveCall as SolCall>::abi_decode_validate(calldata)
    {
        return ApprovalRequest::permit(
            chain,
            contract_address.to_string(),
            format!("{:#x}", call.spender),
            ApprovalValue::from_raw(&call.amount.to_string()),
            Some(call.expiration.to::<u64>()),
            Some(format!("{:#x}", call.token)),
            ApprovalMethod::Approve,
        );
    }

    if let Some(operator) = decode_nft_collection_approval_operator(calldata) {
        return ApprovalRequest::nft_collection(chain, contract_address, format!("{operator:#x}"));
    }

    None
}

fn find_field_expiration(fields: &[EIP712Field], name: &str) -> Option<u64> {
    find_field_biguint(fields, name).map(|expiration| u64::try_from(&expiration).unwrap_or(NEVER_EXPIRES))
}

fn find_field_struct_array<'a>(fields: &'a [EIP712Field], name: &str) -> Option<Vec<&'a [EIP712Field]>> {
    fields.iter().find(|field| field.name == name).and_then(|field| match &field.value {
        EIP712TypedValue::Array { items } => Some(
            items
                .iter()
                .filter_map(|item| match item {
                    EIP712TypedValue::Struct { fields } => Some(fields.as_slice()),
                    EIP712TypedValue::Address { .. }
                    | EIP712TypedValue::Uint256 { .. }
                    | EIP712TypedValue::Int256 { .. }
                    | EIP712TypedValue::String { .. }
                    | EIP712TypedValue::Bool { .. }
                    | EIP712TypedValue::Bytes { .. }
                    | EIP712TypedValue::Array { .. } => None,
                })
                .collect(),
        ),
        EIP712TypedValue::Address { .. }
        | EIP712TypedValue::Uint256 { .. }
        | EIP712TypedValue::Struct { .. }
        | EIP712TypedValue::Int256 { .. }
        | EIP712TypedValue::String { .. }
        | EIP712TypedValue::Bool { .. }
        | EIP712TypedValue::Bytes { .. } => None,
    })
}

fn decode_permit_approval(chain: Chain, message: &EIP712Message, contract_address: String, method: ApprovalMethod) -> Option<ApprovalRequest> {
    let fields = &message.message;
    let (approval_value, expiration) = match find_field_bool(fields, "allowed") {
        Some(false) => return None,
        Some(true) => (Some(ApprovalValue::Unlimited), dai_expiration(fields)),
        None => (read_approval_value(fields), find_field_expiration(fields, "deadline")),
    };

    ApprovalRequest::permit(chain, contract_address, find_field_string(fields, "spender")?, approval_value, expiration, None, method)
}

fn dai_expiration(fields: &[EIP712Field]) -> Option<u64> {
    find_field_expiration(fields, "expiry").filter(|expiry| *expiry != 0)
}

fn read_approval_value(fields: &[EIP712Field]) -> Option<ApprovalValue> {
    ApprovalValue::from_raw(&find_field_string(fields, "amount").or_else(|| find_field_string(fields, "value"))?)
}

fn decode_permit2_approval(chain: Chain, message: &EIP712Message, contract_address: String, method: ApprovalMethod) -> Option<ApprovalRequest> {
    let batch_details = find_field_struct_array(&message.message, "details").or_else(|| find_field_struct_array(&message.message, "permitted"));
    if let Some(details) = batch_details {
        return decode_permit2_batch_approval(chain, message, contract_address, details);
    }

    let details = find_permit_details(&message.message)?;
    let expiration = find_field_expiration(details, "expiration")
        .or_else(|| find_field_expiration(&message.message, "sigDeadline"))
        .or_else(|| find_field_expiration(&message.message, "deadline"));

    ApprovalRequest::permit(
        chain,
        contract_address,
        find_field_string(&message.message, "spender")?,
        read_approval_value(details),
        expiration,
        find_field_string(details, "token"),
        method,
    )
}

fn decode_permit2_batch_approval(chain: Chain, message: &EIP712Message, contract_address: String, details: Vec<&[EIP712Field]>) -> Option<ApprovalRequest> {
    if details.is_empty() {
        return None;
    }

    let spender_address = find_field_string(&message.message, "spender")?;
    let token_address = single_token_address(&details);
    let warning_expiration = batch_warning_expiration(&details, &message.message);
    let mut total_value = BigUint::ZERO;

    for detail in details {
        match read_approval_value(detail) {
            Some(ApprovalValue::Exact(value)) => total_value += value,
            Some(ApprovalValue::Unlimited) | None => {
                return ApprovalRequest::permit_batch(chain, contract_address, spender_address, ApprovalValue::Unlimited, token_address, warning_expiration);
            }
        }
    }

    ApprovalRequest::permit_batch(chain, contract_address, spender_address, ApprovalValue::from_value(total_value), token_address, warning_expiration)
}

fn find_permit_details(fields: &[EIP712Field]) -> Option<&[EIP712Field]> {
    if let Some(details) = find_field_struct(fields, "details") {
        return Some(details);
    }

    if let Some(details) = find_field_struct(fields, "permitted") {
        return Some(details);
    }

    fields.iter().find_map(|field| match &field.value {
        EIP712TypedValue::Struct { fields } => {
            let has_value = find_field_string(fields, "amount").is_some() || find_field_string(fields, "value").is_some();
            if has_value {
                return Some(fields.as_slice());
            }
            None
        }
        EIP712TypedValue::Address { .. }
        | EIP712TypedValue::Uint256 { .. }
        | EIP712TypedValue::Int256 { .. }
        | EIP712TypedValue::String { .. }
        | EIP712TypedValue::Bool { .. }
        | EIP712TypedValue::Bytes { .. }
        | EIP712TypedValue::Array { .. } => None,
    })
}

fn single_token_address(details: &[&[EIP712Field]]) -> Option<String> {
    let mut token_address: Option<String> = None;

    for detail in details {
        let next_token_address = find_field_string(detail, "token")?;
        let next_token_address = ethereum_address_checksum(&next_token_address).ok()?;

        match token_address.as_ref() {
            Some(current_token_address) if current_token_address != &next_token_address => return None,
            Some(_) => {}
            None => token_address = Some(next_token_address),
        }
    }

    token_address
}

fn batch_warning_expiration(details: &[&[EIP712Field]], message_fields: &[EIP712Field]) -> Option<u64> {
    details
        .iter()
        .filter_map(|detail| find_field_expiration(detail, "expiration"))
        .chain(find_field_expiration(message_fields, "sigDeadline").into_iter().chain(find_field_expiration(message_fields, "deadline")))
        .max()
}

#[cfg(test)]
mod tests {
    use alloy_primitives::{U160, U256, address, aliases::U48};
    use alloy_sol_types::SolCall;
    use gem_evm::{
        eip712::{EIP712Message, parse_eip712_json},
        permit2::IAllowanceTransfer,
        rpc::EthereumClient,
    };
    use primitives::{
        Chain, DateTime, SimulationPayloadFieldDisplay, SimulationPayloadFieldKind, SimulationPayloadValue, SimulationResult, SimulationWarningType,
        asset_constants::{ETHEREUM_USDC_ASSET_ID, ETHEREUM_USDC_TOKEN_ID},
        contract_constants::{UNISWAP_PERMIT2_CONTRACT, ZKSYNC_UNISWAP_PERMIT2_CONTRACT},
    };
    use serde_json::{Value, json};

    use super::decode_eip712_approval;
    use crate::evm::SimulationClient;

    const CONTRACT_SPENDER_CODE: &str = "0x1234";

    async fn simulate_eip712_message(chain: Chain, message: &EIP712Message) -> SimulationResult {
        let client = EthereumClient::mock_with_code(CONTRACT_SPENDER_CODE);
        SimulationClient::new(&client).simulate_eip712_message(chain, message).await.unwrap()
    }

    async fn simulate_evm_calldata(chain: Chain, calldata: &[u8], contract_address: &str) -> SimulationResult {
        let client = EthereumClient::mock_with_code(CONTRACT_SPENDER_CODE);
        SimulationClient::new(&client).simulate_evm_calldata(chain, calldata, contract_address).await.unwrap()
    }

    fn warning(result: &SimulationResult) -> &SimulationWarningType {
        assert_eq!(result.warnings.len(), 1);
        &result.warnings[0].warning
    }

    fn warning_messages(result: &SimulationResult) -> Vec<Option<&str>> {
        result.warnings.iter().map(|warning| warning.message.as_deref()).collect()
    }

    fn is_permit_warning(warning: &SimulationWarningType) -> bool {
        matches!(warning, SimulationWarningType::PermitApproval(_) | SimulationWarningType::PermitBatchApproval(_))
    }

    fn is_unlimited_warning(warning: &SimulationWarningType) -> bool {
        match warning {
            SimulationWarningType::TokenApproval(a) | SimulationWarningType::PermitApproval(a) => a.value.is_none(),
            SimulationWarningType::PermitBatchApproval(v) => v.is_none(),
            _ => false,
        }
    }

    fn is_token_warning(warning: &SimulationWarningType) -> bool {
        matches!(warning, SimulationWarningType::TokenApproval(_))
    }

    fn is_nft_warning(warning: &SimulationWarningType) -> bool {
        matches!(warning, SimulationWarningType::NftCollectionApproval(_))
    }

    fn kinds(result: &SimulationResult) -> Vec<SimulationPayloadFieldKind> {
        result.payload.iter().map(|field| field.kind.clone()).collect()
    }

    fn primary_kinds(result: &SimulationResult) -> Vec<SimulationPayloadFieldKind> {
        result.payload.iter().filter(|field| field.display == SimulationPayloadFieldDisplay::Primary).map(|field| field.kind.clone()).collect()
    }

    fn permit_message(field: &str, value: Value) -> EIP712Message {
        let mut json: Value = serde_json::from_str(include_str!("../../testdata/permit_excessive_expiration.json")).unwrap();
        json["message"][field] = value;
        parse_eip712_json(&json).unwrap()
    }

    #[tokio::test]
    async fn eip712_permit_simulation_result_contains_payload_and_warnings() {
        let json: Value = serde_json::from_str(include_str!("../../../gem_evm/testdata/1inch_permit.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &message).await;

        assert!(is_permit_warning(warning(&result)));
        assert_eq!(
            kinds(&result),
            vec![
                SimulationPayloadFieldKind::Method,
                SimulationPayloadFieldKind::Contract,
                SimulationPayloadFieldKind::Spender,
                SimulationPayloadFieldKind::Value,
                SimulationPayloadFieldKind::Expiration,
            ]
        );
        assert_eq!(
            primary_kinds(&result),
            vec![
                SimulationPayloadFieldKind::Method,
                SimulationPayloadFieldKind::Contract,
                SimulationPayloadFieldKind::Spender,
                SimulationPayloadFieldKind::Value,
                SimulationPayloadFieldKind::Expiration,
            ]
        );
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Permit"));
        assert_eq!(result.payload[3].value, SimulationPayloadValue::text("Unlimited"));
        assert_eq!(result.header.as_ref().map(|header| header.asset_id.clone()), Some(ETHEREUM_USDC_ASSET_ID.clone()));
        assert_eq!(result.header.as_ref().map(|header| header.is_unlimited), Some(true));
    }

    #[tokio::test]
    async fn eip712_permit_with_excessive_expiration_adds_warning_message() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit_excessive_expiration.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &message).await;

        assert_eq!(result.warnings.len(), 2);
        assert!(is_permit_warning(&result.warnings[0].warning));
        assert_eq!(warning_messages(&result), vec![None, Some("Excessive expiration")]);
    }

    #[tokio::test]
    async fn eip712_permit_with_a_deadline_beyond_u64_warns_and_hides_the_expiration() {
        let deadline = "115792089237316195423570985008687907853269984665640564039457584007913129639935";
        let result = simulate_eip712_message(Chain::Ethereum, &permit_message("deadline", json!(deadline))).await;

        assert!(is_permit_warning(&result.warnings[0].warning));
        assert_eq!(warning_messages(&result), vec![None, Some("Excessive expiration")]);
        assert!(!kinds(&result).contains(&SimulationPayloadFieldKind::Expiration));
    }

    #[tokio::test]
    async fn eip712_permit_reads_hex_values_and_deadlines() {
        for deadline in ["0x2540be3ff", "0X2540BE3FF", "0o112402761777", "0b1001010100000010111110001111111111", "9_999_999_999"] {
            let result = simulate_eip712_message(Chain::Ethereum, &permit_message("deadline", json!(deadline))).await;
            assert_eq!(warning_messages(&result), vec![None, Some("Excessive expiration")], "{deadline}");
            assert_eq!(
                result.payload.iter().find(|field| field.kind == SimulationPayloadFieldKind::Expiration).map(|field| field.value.clone()),
                Some(SimulationPayloadValue::Timestamp(DateTime::checked_from_timestamp(9_999_999_999).unwrap())),
                "{deadline}"
            );
        }

        let result = simulate_eip712_message(Chain::Ethereum, &permit_message("value", json!("0x3e8"))).await;
        assert_eq!(result.payload.iter().find(|field| field.kind == SimulationPayloadFieldKind::Value).and_then(|field| field.value.as_text()), Some("1000"));
    }

    #[test]
    fn eip712_permit_with_an_unreadable_value_or_deadline_is_refused() {
        for field in ["value", "deadline"] {
            let mut json: Value = serde_json::from_str(include_str!("../../testdata/permit_excessive_expiration.json")).unwrap();
            json["message"][field] = json!("not a number");
            assert!(parse_eip712_json(&json).is_err(), "{field}");
        }
    }

    #[tokio::test]
    async fn eip712_dai_permit_is_an_unlimited_approval() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit_dai.json")).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &parse_eip712_json(&json).unwrap()).await;

        assert!(is_unlimited_warning(warning(&result)));
        assert_eq!(
            kinds(&result),
            vec![SimulationPayloadFieldKind::Method, SimulationPayloadFieldKind::Contract, SimulationPayloadFieldKind::Spender, SimulationPayloadFieldKind::Value,]
        );
    }

    #[tokio::test]
    async fn eip712_dai_permit_that_revokes_is_not_an_approval() {
        let mut json: Value = serde_json::from_str(include_str!("../../testdata/permit_dai.json")).unwrap();
        json["message"]["allowed"] = json!(false);

        assert_eq!(simulate_eip712_message(Chain::Ethereum, &parse_eip712_json(&json).unwrap()).await, SimulationResult::default());
    }

    #[tokio::test]
    async fn eip712_permit2_batch_transfer_warns_with_its_total() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit2_batch_transfer.json")).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &parse_eip712_json(&json).unwrap()).await;

        assert_eq!(warning(&result), &SimulationWarningType::PermitBatchApproval(Some(3000_u32.into())));
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Permit Batch"));
    }

    #[test]
    fn eip712_permit2_batch_with_an_unreadable_amount_is_refused() {
        let mut json: Value = serde_json::from_str(include_str!("../../testdata/permit2_batch_transfer.json")).unwrap();
        json["message"]["permitted"][1]["amount"] = json!("not a number");

        assert!(parse_eip712_json(&json).is_err());
    }

    #[tokio::test]
    async fn eip712_permit2_batch_with_a_total_from_the_unlimited_threshold_warns_as_unlimited() {
        let half_threshold = (U256::from(1) << 127usize).to_string();
        let mut json: Value = serde_json::from_str(include_str!("../../testdata/permit2_batch_transfer.json")).unwrap();
        json["message"]["permitted"][0]["amount"] = json!(half_threshold);
        json["message"]["permitted"][1]["amount"] = json!(half_threshold);
        let result = simulate_eip712_message(Chain::Ethereum, &parse_eip712_json(&json).unwrap()).await;

        assert!(is_unlimited_warning(warning(&result)));
    }

    #[tokio::test]
    async fn eip712_permit2_batch_with_a_deadline_beyond_u64_warns() {
        let mut json: Value = serde_json::from_str(include_str!("../../testdata/permit2_batch_transfer.json")).unwrap();
        json["message"]["deadline"] = json!("115792089237316195423570985008687907853269984665640564039457584007913129639935");
        let result = simulate_eip712_message(Chain::Ethereum, &parse_eip712_json(&json).unwrap()).await;

        assert_eq!(warning_messages(&result), vec![None, Some("Excessive expiration")]);
    }

    #[tokio::test]
    async fn eip712_permit2_simulation_result_contains_payload_and_warnings() {
        let json: Value = serde_json::from_str(include_str!("../../../gem_evm/testdata/uniswap_permit2.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &message).await;

        assert!(is_unlimited_warning(warning(&result)));
        assert_eq!(
            kinds(&result),
            vec![
                SimulationPayloadFieldKind::Method,
                SimulationPayloadFieldKind::Contract,
                SimulationPayloadFieldKind::Spender,
                SimulationPayloadFieldKind::Token,
                SimulationPayloadFieldKind::Value,
                SimulationPayloadFieldKind::Expiration,
            ]
        );
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Permit Single"));
        assert_eq!(result.payload[4].value, SimulationPayloadValue::text("Unlimited"));
    }

    #[tokio::test]
    async fn eip712_permit2_batch_sums_finite_values() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit_batch_multiple_tokens.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &message).await;

        assert!(is_permit_warning(warning(&result)));
        assert_eq!(kinds(&result), vec![SimulationPayloadFieldKind::Method, SimulationPayloadFieldKind::Contract, SimulationPayloadFieldKind::Spender]);
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Permit Batch"));
        assert_eq!(result.header, None);
    }

    #[tokio::test]
    async fn eip712_permit2_batch_without_single_token_does_not_claim_warning_asset() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit_batch_multiple_tokens.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &message).await;

        assert_eq!(warning(&result), &SimulationWarningType::PermitBatchApproval(Some(3000000000000000000_u128.into())));
    }

    #[test]
    fn eip712_permit2_batch_preserves_message_spender_address() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit_batch_single_token.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let approval = decode_eip712_approval(Chain::Ethereum, &message).unwrap();

        assert_eq!(approval.spender_address(), "0x3333333333333333333333333333333333333333");
        assert_ne!(approval.spender_address(), UNISWAP_PERMIT2_CONTRACT);
    }

    #[tokio::test]
    async fn eip712_permit2_batch_shows_token_when_all_items_share_token() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit_batch_shared_token.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &message).await;

        assert_eq!(
            kinds(&result),
            vec![SimulationPayloadFieldKind::Method, SimulationPayloadFieldKind::Contract, SimulationPayloadFieldKind::Spender, SimulationPayloadFieldKind::Token]
        );
        assert_eq!(result.payload[3].value, SimulationPayloadValue::address("0x1111111111111111111111111111111111111111"));
    }

    #[tokio::test]
    async fn eip712_permit2_batch_with_excessive_expiration_adds_warning_message() {
        let json: Value = serde_json::from_str(include_str!("../../testdata/permit_batch_excessive_expiration.json")).unwrap();
        let message = parse_eip712_json(&json).unwrap();
        let result = simulate_eip712_message(Chain::Ethereum, &message).await;

        assert_eq!(warning_messages(&result), vec![None, Some("Excessive expiration")]);
    }

    #[tokio::test]
    async fn erc20_approve_simulation_result_contains_payload_and_warnings() {
        let spender = address!("1111111111111111111111111111111111111111");
        let value = U256::MAX;
        let calldata = gem_evm::contracts::IERC20::approveCall { spender, value }.abi_encode();

        let result = simulate_evm_calldata(Chain::Ethereum, &calldata, ETHEREUM_USDC_TOKEN_ID).await;

        assert!(is_token_warning(warning(&result)));
        assert_eq!(
            kinds(&result),
            vec![SimulationPayloadFieldKind::Method, SimulationPayloadFieldKind::Contract, SimulationPayloadFieldKind::Spender, SimulationPayloadFieldKind::Value]
        );
        assert_eq!(
            primary_kinds(&result),
            vec![SimulationPayloadFieldKind::Method, SimulationPayloadFieldKind::Contract, SimulationPayloadFieldKind::Spender, SimulationPayloadFieldKind::Value]
        );
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Approve"));
        assert_eq!(result.payload[3].value, SimulationPayloadValue::text("Unlimited"));
    }

    #[tokio::test]
    async fn erc20_approve_from_the_unlimited_threshold_simulates_as_unlimited() {
        let spender = address!("1111111111111111111111111111111111111111");
        let threshold = U256::from(1) << 128;
        let cases = [
            (U256::MAX, "Unlimited"),
            (U256::MAX - U256::from(1), "Unlimited"),
            (threshold, "Unlimited"),
            (threshold - U256::from(1), "340282366920938463463374607431768211455"),
            (U256::from(1_000_000), "1000000"),
        ];

        for (value, expected) in cases {
            let calldata = gem_evm::contracts::IERC20::approveCall { spender, value }.abi_encode();
            let result = simulate_evm_calldata(Chain::Ethereum, &calldata, ETHEREUM_USDC_TOKEN_ID).await;
            let is_unlimited = expected == "Unlimited";

            assert_eq!(result.payload[3].value, SimulationPayloadValue::text(expected));
            assert_eq!(result.header.as_ref().map(|header| header.is_unlimited), Some(is_unlimited));
            assert!(is_token_warning(warning(&result)));
            assert_eq!(is_unlimited_warning(warning(&result)), is_unlimited);
        }
    }

    #[tokio::test]
    async fn permits_near_the_uint160_max_simulate_as_unlimited() {
        let near_max = (U160::MAX - U160::from(1)).to_string();
        let permit = simulate_eip712_message(Chain::Ethereum, &permit_message("value", json!(near_max))).await;
        assert!(is_unlimited_warning(warning(&permit)));

        let call = IAllowanceTransfer::approveCall {
            token: address!("A0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"),
            spender: address!("1111111111111111111111111111111111111111"),
            amount: U160::MAX - U160::from(1),
            expiration: U48::from(1_800_000_000u64),
        };
        let permit2 = simulate_evm_calldata(Chain::Ethereum, &call.abi_encode(), UNISWAP_PERMIT2_CONTRACT).await;
        assert_eq!(permit2.payload[4].value, SimulationPayloadValue::text("Unlimited"));
        assert_eq!(permit2.header.as_ref().map(|header| header.is_unlimited), Some(true));
    }

    #[tokio::test]
    async fn erc20_allowance_increases_simulate_as_approve() {
        let spender = address!("1111111111111111111111111111111111111111");
        let increases = [
            gem_evm::contracts::IERC20::increaseAllowanceCall { spender, addedValue: U256::from(100) }.abi_encode(),
            gem_evm::contracts::IERC20::increaseApprovalCall { spender, addedValue: U256::from(100) }.abi_encode(),
        ];

        for calldata in increases {
            let result = simulate_evm_calldata(Chain::Ethereum, &calldata, ETHEREUM_USDC_TOKEN_ID).await;

            assert!(is_token_warning(warning(&result)));
            assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Approve"));
            assert_eq!(result.payload[2].value, SimulationPayloadValue::address("0x1111111111111111111111111111111111111111"));
            assert_eq!(result.payload[3].value, SimulationPayloadValue::text("100"));
            assert_eq!(result.header.as_ref().map(|header| header.asset_id.clone()), Some(ETHEREUM_USDC_ASSET_ID.clone()));
        }
    }

    #[tokio::test]
    async fn permit2_approve_simulates_token_spender_and_expiration() {
        let call = IAllowanceTransfer::approveCall {
            token: address!("A0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48"),
            spender: address!("1111111111111111111111111111111111111111"),
            amount: U160::MAX,
            expiration: U48::from(1_800_000_000u64),
        };
        let calldata = call.abi_encode();

        let result = simulate_evm_calldata(Chain::Ethereum, &calldata, UNISWAP_PERMIT2_CONTRACT).await;

        assert!(is_token_warning(&result.warnings[0].warning));
        assert_eq!(
            kinds(&result),
            vec![
                SimulationPayloadFieldKind::Method,
                SimulationPayloadFieldKind::Contract,
                SimulationPayloadFieldKind::Spender,
                SimulationPayloadFieldKind::Token,
                SimulationPayloadFieldKind::Value,
                SimulationPayloadFieldKind::Expiration,
            ]
        );
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Approve"));
        assert_eq!(result.payload[1].value, SimulationPayloadValue::address(UNISWAP_PERMIT2_CONTRACT));
        assert_eq!(result.payload[2].value, SimulationPayloadValue::address("0x1111111111111111111111111111111111111111"));
        assert_eq!(result.payload[3].value, SimulationPayloadValue::address(ETHEREUM_USDC_TOKEN_ID));
        assert_eq!(result.payload[4].value, SimulationPayloadValue::text("Unlimited"));
        assert_eq!(result.payload[5].value, SimulationPayloadValue::unix_timestamp(1_800_000_000));
        assert_eq!(result.header.as_ref().map(|header| header.asset_id.clone()), Some(ETHEREUM_USDC_ASSET_ID.clone()));

        let zksync = simulate_evm_calldata(Chain::ZkSync, &calldata, ZKSYNC_UNISWAP_PERMIT2_CONTRACT).await;
        assert!(is_token_warning(&zksync.warnings[0].warning));
        assert_eq!(kinds(&zksync), kinds(&result));
        assert_eq!(zksync.payload[2].value, result.payload[2].value);

        let other_contract = simulate_evm_calldata(Chain::Ethereum, &calldata, "0x2222222222222222222222222222222222222222").await;
        assert_eq!(kinds(&other_contract), vec![SimulationPayloadFieldKind::Contract]);
        let other_chain = simulate_evm_calldata(Chain::Ethereum, &calldata, ZKSYNC_UNISWAP_PERMIT2_CONTRACT).await;
        assert_eq!(kinds(&other_chain), vec![SimulationPayloadFieldKind::Contract]);
    }

    #[tokio::test]
    async fn erc20_approve_requires_matching_selector() {
        let spender = address!("1111111111111111111111111111111111111111");
        let value = U256::MAX;
        let mut calldata = gem_evm::contracts::IERC20::approveCall { spender, value }.abi_encode();
        calldata[..4].copy_from_slice(&[0_u8; 4]);

        let result = simulate_evm_calldata(Chain::Ethereum, &calldata, ETHEREUM_USDC_TOKEN_ID).await;

        assert_eq!(result.warnings.len(), 0);
        assert_eq!(result.payload.len(), 1);
        assert_eq!(result.payload[0].kind, SimulationPayloadFieldKind::Contract);
    }

    #[tokio::test]
    async fn erc721_set_approval_for_all_simulation_result_contains_payload_and_warnings() {
        let operator = address!("1111111111111111111111111111111111111111");
        let calldata = gem_evm::contracts::IERC721::setApprovalForAllCall { operator, approved: true }.abi_encode();

        let result = simulate_evm_calldata(Chain::Ethereum, &calldata, "0x57f1887a8BF19b14fC0dF6Fd9B2acc9Af147eA85").await;

        assert!(is_nft_warning(warning(&result)));
        assert_eq!(kinds(&result), vec![SimulationPayloadFieldKind::Method, SimulationPayloadFieldKind::Contract, SimulationPayloadFieldKind::Spender]);
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Set Approval For All"));
    }

    #[tokio::test]
    async fn erc721_set_approval_for_all_false_returns_empty_result() {
        let operator = address!("1111111111111111111111111111111111111111");
        let calldata = gem_evm::contracts::IERC721::setApprovalForAllCall { operator, approved: false }.abi_encode();

        let result = simulate_evm_calldata(Chain::Ethereum, &calldata, "0x57f1887a8BF19b14fC0dF6Fd9B2acc9Af147eA85").await;

        assert_eq!(result.warnings.len(), 0);
        assert_eq!(result.payload.len(), 1);
        assert_eq!(result.payload[0].kind, SimulationPayloadFieldKind::Contract);
    }

    #[tokio::test]
    async fn erc1155_set_approval_for_all_simulation_result_contains_payload_and_warnings() {
        let operator = address!("1111111111111111111111111111111111111111");
        let calldata = gem_evm::contracts::IERC1155::setApprovalForAllCall { operator, approved: true }.abi_encode();

        let result = simulate_evm_calldata(Chain::Ethereum, &calldata, "0x495f947276749Ce646f68AC8c248420045cb7b5e").await;

        assert!(is_nft_warning(warning(&result)));
        assert_eq!(primary_kinds(&result), vec![SimulationPayloadFieldKind::Method, SimulationPayloadFieldKind::Contract, SimulationPayloadFieldKind::Spender]);
        assert_eq!(result.payload[0].value, SimulationPayloadValue::text("Set Approval For All"));
    }
}
