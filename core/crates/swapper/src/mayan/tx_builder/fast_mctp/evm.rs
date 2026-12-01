use super::{FAST_MCTP_PAYLOAD_TYPE_DEFAULT, FAST_MCTP_PAYLOAD_TYPE_ORDER, circle_max_fee64, fast_mctp_contract, fast_mctp_input_contract, fast_mctp_min_finality, redeem_relayer_fee, referrer_bytes, token_out};
use crate::{
    Quote, RpcProvider, SwapperError, SwapperQuoteData,
    mayan::{
        cctp_domain::{CCTP_TOKEN_DECIMALS, domain_for_wormhole_chain},
        client::MayanClient,
        model::{GetSwapEvmParams, GetSwapEvmResponse, MayanFastMctpQuote, QuoteType},
        tx_builder::{
            address::native_address_to_bytes32,
            amount::{fractional_amount, gas_drop_amount, min_amount_out, optional_bps_u8, required_u64},
            evm::{self as evm_builder, EvmForwarderProtocolCall, EvmSwapForwardData, EvmTransaction},
            route::quote_destination_address,
        },
        wormhole_chain::id_for_name as wormhole_chain_id,
    },
};
use alloy_primitives::{Address, Bytes, FixedBytes, U256};
use alloy_sol_types::{SolCall, sol};
use gem_client::Client;
use gem_evm::EVM_ZERO_ADDRESS;
use std::{fmt::Debug, str::FromStr, sync::Arc};

sol! {
    #[derive(Debug, PartialEq)]
    interface MayanFastMctp {
        struct OrderPayload {
            uint8 payloadType;
            bytes32 destAddr;
            bytes32 tokenOut;
            uint64 amountOutMin;
            uint64 gasDrop;
            uint64 redeemFee;
            uint64 refundFee;
            uint64 deadline;
            bytes32 referrerAddr;
            uint8 referrerBps;
        }

        function bridge(
            address tokenIn,
            uint256 amountIn,
            uint64 redeemFee,
            uint256 circleMaxFee,
            uint64 gasDrop,
            bytes32 destAddr,
            uint32 destDomain,
            bytes32 referrerAddress,
            uint8 referrerBps,
            uint8 payloadType,
            uint32 minFinalityThreshold,
            bytes customPayload
        ) external;
        function createOrder(address tokenIn, uint256 amountIn, uint256 circleMaxFee, uint32 destDomain, uint32 minFinalityThreshold, OrderPayload orderPayload) external;
    }
}

fn fast_mctp_protocol_call(quote: &Quote, route: &MayanFastMctpQuote) -> Result<EvmForwarderProtocolCall, SwapperError> {
    if route.has_auction == Some(true) {
        fast_mctp_create_order_call(quote, route)
    } else {
        fast_mctp_bridge_call(quote, route)
    }
}

fn fast_mctp_create_order_call(quote: &Quote, route: &MayanFastMctpQuote) -> Result<EvmForwarderProtocolCall, SwapperError> {
    let contract_address = Address::from_str(fast_mctp_contract(route)?)?;
    let destination_chain_id = wormhole_chain_id(&route.to_chain)?;
    let destination_address = FixedBytes::from(native_address_to_bytes32(quote_destination_address(quote), destination_chain_id)?);
    let amount_in = U256::from_str(&route.effective_amount_in64)?;
    let token_in = Address::from_str(fast_mctp_input_contract(route)?)?;
    let circle_max_fee = U256::from_str(circle_max_fee64(route)?)?;
    let data = MayanFastMctp::createOrderCall {
        tokenIn: token_in,
        amountIn: amount_in,
        circleMaxFee: circle_max_fee,
        destDomain: domain_for_wormhole_chain(&route.to_chain)?.id(),
        minFinalityThreshold: fast_mctp_min_finality(route)?,
        orderPayload: MayanFastMctp::OrderPayload {
            payloadType: FAST_MCTP_PAYLOAD_TYPE_ORDER,
            destAddr: destination_address,
            tokenOut: FixedBytes::from(token_out(route)?),
            amountOutMin: min_amount_out(&route.min_amount_out, route.to_token.decimals, &route.to_chain, &QuoteType::FastMctp)?,
            gasDrop: gas_drop_amount(&route.gas_drop, &route.to_chain, &QuoteType::FastMctp, false)?,
            redeemFee: redeem_relayer_fee(route)?,
            refundFee: required_u64(route.refund_relayer_fee64.as_deref())?,
            deadline: route.deadline()?,
            referrerAddr: FixedBytes::from(referrer_bytes(route)?),
            referrerBps: optional_bps_u8(route.referrer_bps)?,
        },
    }
    .abi_encode();
    Ok(EvmForwarderProtocolCall::new(amount_in, contract_address, data))
}

fn fast_mctp_bridge_call(quote: &Quote, route: &MayanFastMctpQuote) -> Result<EvmForwarderProtocolCall, SwapperError> {
    let contract_address = Address::from_str(fast_mctp_contract(route)?)?;
    let destination_chain_id = wormhole_chain_id(&route.to_chain)?;
    let amount_in = U256::from_str(&route.effective_amount_in64)?;
    let token_in = Address::from_str(fast_mctp_input_contract(route)?)?;
    let data = MayanFastMctp::bridgeCall {
        tokenIn: token_in,
        amountIn: amount_in,
        redeemFee: redeem_relayer_fee(route)?,
        circleMaxFee: U256::from_str(circle_max_fee64(route)?)?,
        gasDrop: gas_drop_amount(&route.gas_drop, &route.to_chain, &QuoteType::FastMctp, false)?,
        destAddr: FixedBytes::from(native_address_to_bytes32(quote_destination_address(quote), destination_chain_id)?),
        destDomain: domain_for_wormhole_chain(&route.to_chain)?.id(),
        referrerAddress: FixedBytes::from(referrer_bytes(route)?),
        referrerBps: optional_bps_u8(route.referrer_bps)?,
        payloadType: FAST_MCTP_PAYLOAD_TYPE_DEFAULT,
        minFinalityThreshold: fast_mctp_min_finality(route)?,
        customPayload: Bytes::new(),
    }
    .abi_encode();
    Ok(EvmForwarderProtocolCall::new(amount_in, contract_address, data))
}

pub async fn build_quote_data<C>(client: &MayanClient<C>, quote: &Quote, route: &MayanFastMctpQuote, rpc_provider: Arc<dyn RpcProvider>) -> Result<SwapperQuoteData, SwapperError>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    evm_builder::build_quote_data(build(client, quote, route), quote, rpc_provider).await
}

async fn build<C>(client: &MayanClient<C>, quote: &Quote, route: &MayanFastMctpQuote) -> Result<EvmTransaction, SwapperError>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    let protocol_call = fast_mctp_protocol_call(quote, route)?;
    if route.from_token.contract.eq_ignore_ascii_case(fast_mctp_input_contract(route)?) {
        return build_direct_forward_transaction(route, &protocol_call);
    }

    build_swap_forward_transaction(client, route, &protocol_call).await
}

fn build_direct_forward_transaction(route: &MayanFastMctpQuote, protocol_call: &EvmForwarderProtocolCall) -> Result<EvmTransaction, SwapperError> {
    if route.from_token.contract.eq_ignore_ascii_case(EVM_ZERO_ADDRESS) {
        return Err(SwapperError::transaction_error("Mayan FastMCTP does not support direct native order creation"));
    }

    Ok(evm_builder::build_forward_erc20_transaction(Address::from_str(&route.from_token.contract)?, protocol_call, "0"))
}

async fn build_swap_forward_transaction<C>(client: &MayanClient<C>, route: &MayanFastMctpQuote, protocol_call: &EvmForwarderProtocolCall) -> Result<EvmTransaction, SwapperError>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    let fast_mctp_input_contract = fast_mctp_input_contract(route)?;
    let min_middle_amount = fractional_amount::<U256>(route.min_middle_amount.as_ref().ok_or(SwapperError::InvalidRoute)?, CCTP_TOKEN_DECIMALS)?;
    let swap: GetSwapEvmResponse = client.get_swap_evm(GetSwapEvmParams::new(route, fast_mctp_input_contract.to_string(), route.destination_referrer_address()?)).await?;
    let swap = EvmSwapForwardData::new(&swap.swap_router_address, &swap.swap_router_calldata, fast_mctp_input_contract, min_middle_amount)?;

    if route.from_token.contract.eq_ignore_ascii_case(EVM_ZERO_ADDRESS) {
        return Ok(evm_builder::build_swap_and_forward_eth_transaction(protocol_call, swap, protocol_call.amount_in, protocol_call.amount_in.to_string()));
    }

    Ok(evm_builder::build_swap_and_forward_erc20_transaction(Address::from_str(&route.from_token.contract)?, protocol_call, swap, "0"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{QuoteRequest, SwapperQuoteAsset, alien::mock::ProviderMock, mayan::constants::MAYAN_FORWARDER, testkit::mock_quote};
    use alloy_primitives::address;
    use gem_client::testkit::MockClient;
    use num_bigint::BigUint;
    use primitives::{
        asset_constants::{ARBITRUM_USDC_ASSET_ID, BASE_USDC_ASSET_ID, BASE_USDC_TOKEN_ID},
        decode_hex,
        hex::encode_with_0x,
        swap::{ApprovalData, EVM_REFERRAL_ADDRESS},
    };

    #[tokio::test]
    async fn test_build_quote_data() {
        let client = MayanClient::new(MockClient::new());
        let rpc_provider = Arc::new(ProviderMock::mock_json_rpc_result(&encode_with_0x(&U256::ZERO.to_be_bytes::<32>())));
        let recipient = address!("0x1111111111111111111111111111111111111111");
        let request = QuoteRequest {
            destination_address: recipient.to_string(),
            value: BigUint::from(100_000_000u64),
            ..mock_quote(SwapperQuoteAsset::from(BASE_USDC_ASSET_ID.clone()), SwapperQuoteAsset::from(ARBITRUM_USDC_ASSET_ID.clone()))
        };
        let token_in: Address = BASE_USDC_TOKEN_ID.parse().unwrap();
        let amount_in = U256::from(100_000_000u64);
        let referrer = EVM_REFERRAL_ADDRESS.parse::<Address>().unwrap().into_word();
        let bridge = MayanFastMctp::bridgeCall {
            tokenIn: token_in,
            amountIn: amount_in,
            redeemFee: 40948,
            circleMaxFee: U256::from(14301u64),
            gasDrop: 0,
            destAddr: recipient.into_word(),
            destDomain: 3,
            referrerAddress: referrer,
            referrerBps: 50,
            payloadType: FAST_MCTP_PAYLOAD_TYPE_DEFAULT,
            minFinalityThreshold: 1,
            customPayload: Bytes::new(),
        };
        let order = MayanFastMctp::createOrderCall {
            tokenIn: token_in,
            amountIn: amount_in,
            circleMaxFee: U256::from(14301u64),
            destDomain: 3,
            minFinalityThreshold: 1,
            orderPayload: MayanFastMctp::OrderPayload {
                payloadType: FAST_MCTP_PAYLOAD_TYPE_ORDER,
                destAddr: recipient.into_word(),
                tokenOut: address!("0xFd086bC7CD5C481DCC9C85ebE478A1C0b69FCbb9").into_word(),
                amountOutMin: 98307849,
                gasDrop: 0,
                redeemFee: 133707,
                refundFee: 37824,
                deadline: 1796133179,
                referrerAddr: referrer,
                referrerBps: 50,
            },
        };

        for (route, protocol_data) in [(MayanFastMctpQuote::mock_evm_bridge(), bridge.abi_encode()), (MayanFastMctpQuote::mock_evm(), order.abi_encode())] {
            let data = build_quote_data(&client, &Quote::mock_with_request(&request), &route, rpc_provider.clone()).await.unwrap();

            assert_eq!((data.to.as_str(), &data.value), (MAYAN_FORWARDER, &BigUint::ZERO));
            assert_eq!(data.approval, Some(ApprovalData::make(BASE_USDC_TOKEN_ID, MAYAN_FORWARDER, request.value.clone(), true)));
            assert_eq!(
                evm_builder::MayanForwarder::forwardERC20Call::abi_decode(&decode_hex(&data.data).unwrap()).unwrap(),
                evm_builder::MayanForwarder::forwardERC20Call {
                    tokenIn: token_in,
                    amountIn: amount_in,
                    permitParams: Default::default(),
                    mayanProtocol: address!("0xC1062b7C5Dc8E4b1Df9F200fe360cDc0eD6e7741"),
                    protocolData: protocol_data.into(),
                }
            );
        }
    }
}
