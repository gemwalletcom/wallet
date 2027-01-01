use std::str::FromStr;

use gem_ton::models::TonConnectMessage;
use num_bigint::BigUint;
use num_traits::Zero;
use primitives::{
    TransactionAssetValue, TransactionSwapMetadata,
    swap::{ApprovalData, EVM_REFERRAL_ADDRESS, SwapFailureReason, SwapStatus},
};

use super::{
    asset::map_currency_to_asset_id,
    chain::RelayChain,
    contracts,
    model::{RelayQuoteResponse, RelayRequest, RelayRequestAppFees, RelayRequestData},
};
use crate::{
    Deployment, SwapResult, SwapperError, SwapperProvider, SwapperQuoteData,
    approval::{DEFAULT_EVM_SWAP_GAS_LIMIT, DEFAULT_TRON_SWAP_ENERGY_LIMIT, get_swap_gas_limit_with_approval},
};

pub fn validate_quote_response(from_chain: RelayChain, quote_response: &RelayQuoteResponse, value: &BigUint) -> Result<(), SwapperError> {
    match from_chain {
        RelayChain::Bitcoin => map_bitcoin_quote_data(quote_response, value).map(drop),
        RelayChain::Evm(_) | RelayChain::Tron | RelayChain::Ton => validate_targets(from_chain, quote_response),
        RelayChain::Solana => Ok(()),
        RelayChain::Xrp => map_xrp_quote_data(quote_response, value).and_then(|_| validate_targets(from_chain, quote_response)),
    }
}

fn validate_targets(from_chain: RelayChain, quote_response: &RelayQuoteResponse) -> Result<(), SwapperError> {
    let chain = from_chain.to_chain();
    let contracts = contracts::contracts(chain).targets;
    for target in quote_response.targets() {
        if !Deployment::contains(chain, &contracts, &from_chain.contract_address(&target)?) {
            return Err(SwapperError::InvalidRoute);
        }
    }
    Ok(())
}

pub fn map_bitcoin_quote_data(quote_response: &RelayQuoteResponse, value: &BigUint) -> Result<SwapperQuoteData, SwapperError> {
    let (deposit_address, deposit) = quote_response.get_deposit_address().ok_or(SwapperError::InvalidRoute)?;
    if deposit.amount != value.to_string() {
        return Err(SwapperError::InvalidRoute);
    }
    Ok(SwapperQuoteData::new_transfer(deposit_address.to_string(), value.clone(), None))
}

pub fn map_xrp_quote_data(quote_response: &RelayQuoteResponse, value: &BigUint) -> Result<SwapperQuoteData, SwapperError> {
    let xrp = quote_response.get_xrp_step().filter(|xrp| &xrp.amount == value).ok_or(SwapperError::InvalidRoute)?;
    Ok(SwapperQuoteData::new_transfer(xrp.to.clone(), value.clone(), Some(xrp.memo.clone())))
}

pub fn map_evm_quote_data(quote_response: &RelayQuoteResponse, approval: Option<ApprovalData>) -> Result<SwapperQuoteData, SwapperError> {
    let evm = quote_response.get_evm_step().ok_or(SwapperError::InvalidRoute)?;
    let gas_limit = get_swap_gas_limit_with_approval(&approval, evm.gas_limit_with_buffer(), DEFAULT_EVM_SWAP_GAS_LIMIT);
    let call_data = evm.data.clone().unwrap_or_default();
    Ok(SwapperQuoteData::new_contract(
        evm.to.clone(),
        BigUint::from_str(&evm.value).map_err(SwapperError::compute_quote_error)?,
        call_data,
        approval,
        gas_limit,
    ))
}

pub fn map_tron_quote_data(quote_response: &RelayQuoteResponse, approval: Option<ApprovalData>) -> Result<SwapperQuoteData, SwapperError> {
    let tron = quote_response.get_tron_step().ok_or(SwapperError::InvalidRoute)?;
    let transaction = tron.trigger_smart_contract().ok_or(SwapperError::InvalidRoute)?;
    let contract = RelayChain::Tron.contract_address(&transaction.contract_address)?;
    let gas_limit = get_swap_gas_limit_with_approval(&approval, None, DEFAULT_TRON_SWAP_ENERGY_LIMIT);
    Ok(SwapperQuoteData::new_contract(
        contract,
        BigUint::from(transaction.call_value.unwrap_or_default()),
        transaction.data.clone(),
        approval,
        gas_limit,
    ))
}

pub fn map_ton_quote_data(quote_response: &RelayQuoteResponse) -> Result<SwapperQuoteData, SwapperError> {
    let ton = quote_response.get_ton_step().ok_or(SwapperError::InvalidRoute)?;
    let messages = ton
        .messages
        .iter()
        .map(|message| Ok(TonConnectMessage::new(RelayChain::Ton.contract_address(&message.to)?, &BigUint::from_str(&message.value)?, Some(message.body.clone()))))
        .collect::<Result<Vec<_>, SwapperError>>()?;
    TonConnectMessage::swap_quote_data(&messages).map_err(|_| SwapperError::InvalidRoute)
}

fn map_referral_fee(app_fees: Option<&RelayRequestAppFees>) -> Option<TransactionAssetValue> {
    let app_fees = app_fees?;
    let currency = app_fees.currency.as_ref()?;
    let value: BigUint = app_fees
        .actual
        .iter()
        .filter(|fee| fee.recipient.as_deref().is_some_and(|recipient| recipient.eq_ignore_ascii_case(EVM_REFERRAL_ADDRESS)))
        .filter_map(|fee| fee.amount.as_ref())
        .sum();
    if value.is_zero() {
        return None;
    }
    let chain = RelayChain::from_chain_id(currency.chain_id)?.to_chain();
    Some(TransactionAssetValue {
        asset_id: map_currency_to_asset_id(chain, &currency.address),
        value,
    })
}

fn map_refund(data: &RelayRequestData) -> Option<TransactionAssetValue> {
    let refund = data.refund_currency_data.as_ref()?;
    let chain = RelayChain::from_chain_id(refund.currency.chain_id)?.to_chain();
    Some(TransactionAssetValue::new(map_currency_to_asset_id(chain, &refund.currency.address), BigUint::from_str(refund.amount.as_deref()?).ok()?))
}

fn map_failure_reason(reason: &str) -> SwapFailureReason {
    match reason {
        "SLIPPAGE" | "TOO_LITTLE_RECEIVED" | "SWAP_IMPACT_TOO_HIGH" => SwapFailureReason::Slippage,
        "NO_QUOTES" | "NO_INTERNAL_SWAP_ROUTES_FOUND" | "INSUFFICIENT_POOL_LIQUIDITY" | "SOLVER_CAPACITY_EXCEEDED" | "SOLVER_BALANCE_TOO_LOW" => SwapFailureReason::NoLiquidity,
        "DEPOSITED_AMOUNT_TOO_LOW_TO_FILL" | "NEGATIVE_NEW_AMOUNT_AFTER_FEES" | "AMOUNT_TOO_LOW_TO_REFUND" => SwapFailureReason::BelowMinimum,
        "TTL_EXPIRED" | "ORDER_EXPIRED" | "PROTOCOL_DEADLINE_EXPIRED" | "SIGNATURE_EXPIRED" | "DEPOSIT_CONFIRMATION_TIMEOUT" => SwapFailureReason::Expired,
        "BLOCKED_WALLET" => SwapFailureReason::Rejected,
        "EXECUTION_REVERTED" | "TRANSACTION_REVERTED" | "TRANSACTION_TOO_LARGE" | "TRANSACTION_SUBMISSION_FAILED" | "TRANSACTION_NOT_INCLUDED" | "GENERATE_SWAP_FAILED" | "MISSING_REVERT_DATA" => SwapFailureReason::ExecutionFailed,
        _ => SwapFailureReason::Other(reason.to_string()),
    }
}

pub fn map_swap_result(request: &RelayRequest) -> SwapResult {
    let status = request.swap_status();
    let metadata = request.data.as_ref().and_then(|data| {
        let route = data.route.as_ref()?;
        let currency_in = route.currency_in()?;
        let currency_out = route.currency_out()?;
        let from_chain = RelayChain::from_chain_id(currency_in.currency.chain_id)?.to_chain();
        let to_chain = RelayChain::from_chain_id(currency_out.currency.chain_id)?.to_chain();
        Some(
            TransactionSwapMetadata::new(
                map_currency_to_asset_id(from_chain, &currency_in.currency.address),
                BigUint::from_str(currency_in.amount.as_deref()?).ok()?,
                map_currency_to_asset_id(to_chain, &currency_out.currency.address),
                BigUint::from_str(currency_out.amount.as_deref()?).ok()?,
                SwapperProvider::Relay,
            )
            .with_referral_fee(map_referral_fee(data.app_fees.as_ref()))
            .with_refund(map_refund(data).filter(|_| status == SwapStatus::Refunded)),
        )
    });

    SwapResult {
        metadata,
        reason: request.data.as_ref().and_then(|data| data.refund_fail_reason.as_deref().or(data.fail_reason.as_deref())).map(map_failure_reason),
        ..SwapResult::from(status)
    }
    .with_payout(request.data.as_ref().and_then(|data| data.out_txs.last()?.tx_hash.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay::model::{RelayQuoteResponse, RelayRequest, RelayRequestsResponse, RelayStatus, Step};
    use primitives::{
        AssetId, Chain, TransactionId,
        asset_constants::{BASE_USDC_ASSET_ID, ETHEREUM_USDC_ASSET_ID},
        chain_evm::EVMChain,
    };

    #[test]
    fn test_validate_quote_response_binds_targets_to_shipped_contracts() {
        let celo = include_str!("testdata/quote_celo_native_to_bsc_usdt.json");
        let shipped: RelayQuoteResponse = serde_json::from_str(celo).unwrap();
        assert!(validate_quote_response(RelayChain::Evm(EVMChain::Celo), &shipped, &BigUint::ZERO).is_ok());

        let tron: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_tron_to_base_usdc.json")).unwrap();
        assert!(validate_quote_response(RelayChain::Tron, &tron, &BigUint::ZERO).is_ok(), "a hex Tron contract matches the shipped base58 depository");

        let foreign: RelayQuoteResponse = serde_json::from_str(&celo.replace("0xccc88a9d1b4ed6b0eaba998850414b24f1c315be", "0x0000000000000000000000000000000000000001")).unwrap();
        assert_eq!(validate_quote_response(RelayChain::Evm(EVMChain::Celo), &foreign, &BigUint::ZERO).unwrap_err(), SwapperError::InvalidRoute);

        let mut ton: serde_json::Value = serde_json::from_str(include_str!("testdata/quote_ton_to_base_usdc.json")).unwrap();
        let shipped_ton: RelayQuoteResponse = serde_json::from_value(ton.clone()).unwrap();
        assert!(validate_quote_response(RelayChain::Ton, &shipped_ton, &BigUint::ZERO).is_ok());
        let step = ton["steps"].as_array_mut().unwrap().iter_mut().find(|step| step["data"]["messages"].is_array()).unwrap();
        let messages = step["data"]["messages"].as_array_mut().unwrap();
        let mut drain = messages[0].clone();
        drain["to"] = serde_json::Value::String("EQBvW8Z5huBkMJYdnfAEM5JqTNkuWX3diqYENkWsIL0XggGG".to_string());
        messages.push(drain);
        let drained: RelayQuoteResponse = serde_json::from_value(ton).unwrap();
        assert_eq!(
            validate_quote_response(RelayChain::Ton, &drained, &BigUint::ZERO).unwrap_err(),
            SwapperError::InvalidRoute,
            "a second message paying elsewhere is refused"
        );
    }

    #[test]
    fn test_map_xrp_quote_data() {
        let quote = include_str!("testdata/quote_xrp_to_arb_usdc.json");
        let response: RelayQuoteResponse = serde_json::from_str(quote).unwrap();
        let value = BigUint::from(10_000_000u64);
        let memo = "0xa1b3ef6f9a2b6d7c3979b4b7b64efd3a6b54a167aa2d0ee0bc1ab9891bc651c9";
        assert_eq!(
            map_xrp_quote_data(&response, &value).unwrap(),
            SwapperQuoteData::new_transfer("rJBdWA9p5KwBoqSQTyMdg3UHLsJVzGVu5m".to_string(), value.clone(), Some(memo.to_string()))
        );
        assert!(validate_quote_response(RelayChain::Xrp, &response, &value).is_ok());
        assert_eq!(map_xrp_quote_data(&response, &BigUint::from(10_000_001u64)), Err(SwapperError::InvalidRoute));

        let foreign_quote = quote.replace("rJBdWA9p5KwBoqSQTyMdg3UHLsJVzGVu5m", "rHb9CJAWyB4rj91VRWn96DkukG4bwdtyTh");
        let foreign: RelayQuoteResponse = serde_json::from_str(&foreign_quote).unwrap();
        assert_eq!(validate_quote_response(RelayChain::Xrp, &foreign, &value), Err(SwapperError::InvalidRoute));

        let approve: RelayQuoteResponse = serde_json::from_str(&foreign_quote.replace(r#""id": "deposit""#, r#""id": "approve""#).replace(r#""kind": "transaction""#, r#""kind": "signature""#)).unwrap();
        assert_eq!(validate_quote_response(RelayChain::Xrp, &approve, &value), Err(SwapperError::InvalidRoute));
        assert_eq!(map_xrp_quote_data(&approve, &value), Err(SwapperError::InvalidRoute));

        let evm = RelayQuoteResponse::mock_with_steps(vec![Step::mock_transaction("deposit", "0xrouter", "0", "0x")]);
        assert_eq!(map_xrp_quote_data(&evm, &value), Err(SwapperError::InvalidRoute));
    }

    #[test]
    fn test_map_bitcoin_quote_data() {
        let response: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_btc_to_base_usdc.json")).unwrap();
        let value = BigUint::from(2_000_000u64);
        assert_eq!(
            map_bitcoin_quote_data(&response, &value).unwrap(),
            SwapperQuoteData::new_transfer("bc1qa0z550eacdsxytnxf9yk7xvvhqzqvlx2tl44z2".to_string(), value.clone(), None)
        );
        assert_eq!(map_bitcoin_quote_data(&response, &BigUint::from(2_000_001u64)), Err(SwapperError::InvalidRoute));

        let mut missing = response.clone();
        missing.steps[0].deposit_address = None;
        assert_eq!(map_bitcoin_quote_data(&missing, &value), Err(SwapperError::InvalidRoute));
        let evm = RelayQuoteResponse::mock_with_steps(vec![Step::mock_transaction("deposit", "0xrouter", "0", "0x")]);
        assert_eq!(map_bitcoin_quote_data(&evm, &value), Err(SwapperError::InvalidRoute));
        assert_eq!(validate_quote_response(RelayChain::Bitcoin, &evm, &value), Err(SwapperError::InvalidRoute));
        assert_eq!(validate_quote_response(RelayChain::Tron, &evm, &value), Err(SwapperError::InvalidRoute));
        assert_eq!(validate_quote_response(RelayChain::Solana, &evm, &value), Ok(()));
        assert_eq!(validate_quote_response(RelayChain::Bitcoin, &response, &value), Ok(()));
    }

    #[test]
    fn test_map_evm_quote_data() {
        let quote_response = RelayQuoteResponse::mock_with_steps(vec![Step::mock_transaction("swap", "0xrouter", "1000000000000000000", "0xabcdef")]);

        let result = map_evm_quote_data(&quote_response, None).unwrap();

        assert_eq!(result.to, "0xrouter");
        assert_eq!(result.value, BigUint::parse_bytes(b"1000000000000000000", 10).unwrap());
        assert_eq!(result.data, "0xabcdef");
        assert!(result.approval.is_none());
        assert!(result.gas_limit.is_none());
    }

    #[test]
    fn test_map_evm_quote_data_with_approval() {
        let approval = ApprovalData::make("0xtoken", "0xrouter", BigUint::from(1000u64), false);

        let quote_response = RelayQuoteResponse::mock_with_steps(vec![Step::mock_transaction_with_gas("swap", "0xrouter", "0", "0xabcdef", Some(482935))]);
        let result = map_evm_quote_data(&quote_response, Some(approval.clone())).unwrap();

        assert_eq!(result.to, "0xrouter");
        assert_eq!(result.approval, Some(approval.clone()));
        assert_eq!(result.gas_limit, Some("724402".to_string()));

        let quote_response = RelayQuoteResponse::mock_with_steps(vec![Step::mock_transaction("swap", "0xrouter", "0", "0xabcdef")]);
        let result = map_evm_quote_data(&quote_response, Some(approval)).unwrap();

        assert_eq!(result.gas_limit, Some(DEFAULT_EVM_SWAP_GAS_LIMIT.to_string()));
    }

    #[test]
    fn test_map_tron_quote_data() {
        let quote_response: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_tron_usdt_to_base_usdc.json")).unwrap();
        let result = map_tron_quote_data(&quote_response, None).unwrap();

        assert_eq!(result.to, "TXtEs6t2oUWQsNos7m68gbHdE9Q5n6x2oN");
        assert_eq!(result.value, BigUint::from(0u64));
        assert_eq!(
            result.data,
            "e8017952000000000000000000000000f70da97812cb96acdf810712aa562db8dfa3dbef000000000000000000000000a614f803b6fd780986a42c78ec9c7f77e6ded13c00000000000000000000000000000000000000000000000000000000000f42407ea7c6b23ebd61b4a4b5802cfd9ca2ba44bf096a67858bb0efff82111cf096c0"
        );
        assert!(result.approval.is_none());
        assert!(result.gas_limit.is_none());

        let approval = ApprovalData::make("TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t", "TXtEs6t2oUWQsNos7m68gbHdE9Q5n6x2oN", BigUint::from(1000000u64), true);
        let result = map_tron_quote_data(&quote_response, Some(approval.clone())).unwrap();
        assert_eq!(result.approval, Some(approval));
        assert_eq!(result.gas_limit, Some(DEFAULT_TRON_SWAP_ENERGY_LIMIT.to_string()));

        let native_quote: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_tron_to_base_usdc.json")).unwrap();
        let native = map_tron_quote_data(&native_quote, None).unwrap();
        assert_eq!(native.to, "TXtEs6t2oUWQsNos7m68gbHdE9Q5n6x2oN");
        assert_eq!(native.value, BigUint::from(10000000u64));
        assert!(native.approval.is_none());

        assert_eq!(map_evm_quote_data(&quote_response, None).unwrap_err(), SwapperError::InvalidRoute);
    }

    #[test]
    fn test_map_ton_quote_data() {
        let quote_response: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_ton_to_base_usdc.json")).unwrap();
        let result = map_ton_quote_data(&quote_response).unwrap();
        let body = quote_response.get_ton_step().unwrap().messages[0].body.clone();

        assert_eq!(result.to, "EQCrdGsDTqA2t6xRR4N6V4J705F7w_VQbUdHnofsh-8lVIPs");
        assert_eq!(result.value, BigUint::from(5_000_000_000u64));
        assert_eq!(
            serde_json::from_str::<Vec<TonConnectMessage>>(&result.data).unwrap(),
            vec![TonConnectMessage::new("EQCrdGsDTqA2t6xRR4N6V4J705F7w_VQbUdHnofsh-8lVIPs".to_string(), &BigUint::from(5_000_000_000u64), Some(body))]
        );
        assert!(result.approval.is_none());
        assert!(result.gas_limit.is_none());

        assert_eq!(map_evm_quote_data(&quote_response, None).unwrap_err(), SwapperError::InvalidRoute);
        let tron_quote: RelayQuoteResponse = serde_json::from_str(include_str!("testdata/quote_tron_to_base_usdc.json")).unwrap();
        assert_eq!(map_ton_quote_data(&tron_quote).unwrap_err(), SwapperError::InvalidRoute);
    }

    #[test]
    fn test_map_swap_result_payout() {
        let response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_ton_to_robinhood.json")).unwrap();
        assert_eq!(
            map_swap_result(&response.requests[0]).payout_transaction_id,
            Some(TransactionId::new(Chain::Robinhood, "0x490cbdc324b63c851d1036106ce70c8e26c7c51e9c8ebb1faa4764188fab07ad".to_string()))
        );
    }

    #[test]
    fn test_map_swap_result_pending() {
        let response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_eth_usdc_referral_fee.json")).unwrap();
        let mut request = response.requests[0].clone();
        request.status = RelayStatus::Pending;
        request.data.as_mut().unwrap().route.as_mut().unwrap().actual = None;
        let result = map_swap_result(&request);
        let metadata = result.metadata.unwrap();

        assert_eq!(result.status, SwapStatus::Pending);
        assert_eq!(metadata.from, TransactionAssetValue::new(ETHEREUM_USDC_ASSET_ID.clone(), BigUint::from(350_000_000u64)));
        assert_eq!(metadata.to.asset_id.chain, Chain::AvalancheC);
        assert_eq!(metadata.to.value, BigUint::from(30_311_692_286_485_894_522u128), "the quote, as nothing is paid yet");
    }

    #[test]
    fn test_map_bitcoin_swap_result() {
        let response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_btc_to_robinhood.json")).unwrap();
        assert_eq!(
            map_swap_result(&response.requests[0]),
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    AssetId::from_chain(Chain::Bitcoin),
                    BigUint::from(75_357u64),
                    AssetId::from_chain(Chain::Robinhood),
                    BigUint::from(22_836_941_417_936_141u64),
                    SwapperProvider::Relay
                )),
                ..SwapResult::from(SwapStatus::Completed)
            }
        );
        let response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_base_usdc_to_btc.json")).unwrap();
        assert_eq!(
            map_swap_result(&response.requests[0]),
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    BASE_USDC_ASSET_ID.clone(),
                    BigUint::from(109_077_539u64),
                    AssetId::from_chain(Chain::Bitcoin),
                    BigUint::from(137_291u64),
                    SwapperProvider::Relay
                )),
                ..SwapResult::from(SwapStatus::Completed)
            }
        );
    }

    #[test]
    fn test_map_swap_result_referral_fee() {
        let response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_eth_usdc_referral_fee.json")).unwrap();
        let metadata = map_swap_result(response.requests.first().unwrap()).metadata.unwrap();

        assert_eq!(metadata.from.asset_id, ETHEREUM_USDC_ASSET_ID.clone());
        assert_eq!(metadata.from.value, BigUint::from(350000000u64));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionAssetValue {
                asset_id: ETHEREUM_USDC_ASSET_ID.clone(),
                value: BigUint::from(1750000u64),
            })
        );

        let other_app_fee: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_base_eth_to_usdc_other_app_fee.json")).unwrap();
        let metadata = map_swap_result(other_app_fee.requests.first().unwrap()).metadata.unwrap();

        assert_eq!(metadata.referral_fee, None);
    }

    #[test]
    fn test_map_swap_result() {
        let cross_chain_response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_arb_eth_to_base_eth.json")).unwrap();
        let result = map_swap_result(cross_chain_response.requests.first().unwrap());

        assert_eq!(result.status, SwapStatus::Completed);
        let metadata = result.metadata.unwrap();
        assert_eq!(metadata.from.asset_id, AssetId::from_chain(Chain::Arbitrum));
        assert_eq!(metadata.from.value, BigUint::from(60000000000000u64));
        assert_eq!(metadata.to.asset_id, AssetId::from_chain(Chain::Base));
        assert_eq!(metadata.to.value, BigUint::from(49426938842266u64));
        assert_eq!(metadata.provider, Some(SwapperProvider::Relay.as_ref().to_string()));

        let without_app_fee_recipient: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_arb_usdc_without_app_fee_recipient.json")).unwrap();
        let request = without_app_fee_recipient.requests.first().unwrap();

        assert_eq!(map_swap_result(request).status, SwapStatus::Completed);
        assert_eq!(map_referral_fee(request.data.as_ref().unwrap().app_fees.as_ref()), None);

        let same_chain_response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_base_eth_to_wsteth.json")).unwrap();
        let result = map_swap_result(same_chain_response.requests.first().unwrap());

        assert_eq!(result.status, SwapStatus::Completed);
        let metadata = result.metadata.unwrap();
        assert_eq!(metadata.from.asset_id, AssetId::from_chain(Chain::Base));
        assert_eq!(metadata.from.value, BigUint::from(1366348234320898u64));
        assert_eq!(metadata.to.asset_id, AssetId::from_token(Chain::Base, "0xc1CBa3fCea344f92D9239c08C0568f6F2F0ee452"));
        assert_eq!(metadata.to.value, BigUint::from(1101293561931134u64));

        let refunded_response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_base_to_solana_refunded.json")).unwrap();
        let refunded = refunded_response.requests.into_iter().next().unwrap();
        let result = map_swap_result(&refunded);

        assert_eq!(result.status, SwapStatus::Refunded);
        let metadata = result.metadata.unwrap();
        assert_eq!(
            metadata.to.asset_id,
            AssetId::from_token(Chain::Solana, "dZRyAE8tBAdeNujJHnT2s64Q95A38o36jLpxfCCpump"),
            "a refund keeps the asset it was meant to reach"
        );
        assert_eq!(metadata.refund, Some(TransactionAssetValue::new(BASE_USDC_ASSET_ID.clone(), BigUint::from(1121786u32))));

        let failed = RelayRequest { status: RelayStatus::Failure, ..refunded };
        assert_eq!(map_swap_result(&failed).metadata.unwrap().refund, None, "nothing came back until Relay reports the refund");

        let ton_response: RelayRequestsResponse = serde_json::from_str(include_str!("testdata/request_ton_to_robinhood.json")).unwrap();
        let result = map_swap_result(ton_response.requests.first().unwrap());

        assert_eq!(result.status, SwapStatus::Completed);
        let metadata = result.metadata.unwrap();
        assert_eq!(metadata.from.asset_id, AssetId::from_chain(Chain::Ton));
        assert_eq!(metadata.from.value, BigUint::from(2172206291u64));
        assert_eq!(metadata.to.asset_id, AssetId::from_token(Chain::Robinhood, "0x3B542B9B72441e4BA0E70885f983075C51ea5c16"));
        assert_eq!(metadata.to.value, BigUint::parse_bytes(b"201884432306130998993971", 10).unwrap());

        let pending = map_swap_result(&RelayRequest::mock_with_status(RelayStatus::Pending));
        assert_eq!(pending.status, SwapStatus::Pending);
        assert!(pending.metadata.is_none());

        let failed = map_swap_result(&RelayRequest::mock_with_status(RelayStatus::Failure));
        assert_eq!(failed.status, SwapStatus::Pending, "a failed fill Relay can still retry or refund keeps waiting");
        assert!(failed.metadata.is_none());
    }

    #[test]
    fn test_map_quote_data_without_step_data() {
        let quote_response = RelayQuoteResponse::mock_with_steps(vec![Step::mock_empty("approve", "transaction")]);

        assert!(map_evm_quote_data(&quote_response, None).is_err());
    }
}
