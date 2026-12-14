use crate::{
    Quote, RpcProvider, SwapperError, SwapperQuoteData,
    fees::default_referral_address,
    mayan::{
        cctp_domain::CCTP_TOKEN_DECIMALS,
        model::MayanMonoChainQuote,
        tx_builder::{
            amount::fractional_amount,
            evm::{self as evm_builder, EvmForwarderProtocolCall, EvmSwapForwardData, EvmTransaction},
            hypercore::hypercore_deposit_dex,
            route::quote_destination_address,
        },
        wormhole_chain::WormholeChain,
    },
};
use alloy_primitives::{Address, U256};
use alloy_sol_types::{SolCall, sol};
use gem_evm::EVM_ZERO_ADDRESS;
use primitives::asset_constants::HYPEREVM_USDC_TOKEN_ID;
use std::{str::FromStr, sync::Arc};

const MAX_BPS: u32 = 10_000;

sol! {
    #[derive(Debug, PartialEq)]
    interface MayanHyperCoreDeposit {
        function depositToHyperCore(address tokenIn, uint256 amountIn, uint16 referrerBps, address referrerAddr, address destAddr, uint32 destDex) external;
    }
}

fn hypercore_deposit_call(quote: &Quote, route: &MayanMonoChainQuote) -> Result<EvmForwarderProtocolCall, SwapperError> {
    if route.from_chain != WormholeChain::Hyperevm.as_ref() || route.to_chain != WormholeChain::Hypercore.as_ref() {
        return Err(SwapperError::InvalidRoute);
    }

    let contract_address = Address::from_str(&route.mono_chain_mayan_contract)?;
    let amount_in = U256::from_str(&route.effective_amount_in64)?;
    let referrer_address = default_referral_address(quote.request.from_asset.chain());
    let has_referrer = !referrer_address.is_empty();
    let referrer_bps = match route.referrer_bps {
        Some(value) if value <= MAX_BPS => value as u16,
        Some(_) => return Err(SwapperError::InvalidRoute),
        None => 0,
    };
    let data = MayanHyperCoreDeposit::depositToHyperCoreCall {
        tokenIn: Address::from_str(HYPEREVM_USDC_TOKEN_ID)?,
        amountIn: amount_in,
        referrerBps: if has_referrer { referrer_bps } else { 0 },
        referrerAddr: if has_referrer { Address::from_str(&referrer_address)? } else { Address::ZERO },
        destAddr: Address::from_str(quote_destination_address(quote))?,
        destDex: hypercore_deposit_dex(&route.to_token.contract)?,
    }
    .abi_encode();

    Ok(EvmForwarderProtocolCall::new(amount_in, contract_address, data))
}

pub async fn build_quote_data(quote: &Quote, route: &MayanMonoChainQuote, rpc_provider: Arc<dyn RpcProvider>) -> Result<SwapperQuoteData, SwapperError> {
    evm_builder::build_quote_data(build(quote, route), quote, rpc_provider).await
}

async fn build(quote: &Quote, route: &MayanMonoChainQuote) -> Result<EvmTransaction, SwapperError> {
    let deposit_call = hypercore_deposit_call(quote, route)?;
    if route.from_token.contract.eq_ignore_ascii_case(HYPEREVM_USDC_TOKEN_ID) {
        return build_direct_forward_transaction(&deposit_call);
    }

    build_swap_forward_transaction(route, &deposit_call)
}

fn build_direct_forward_transaction(deposit_call: &EvmForwarderProtocolCall) -> Result<EvmTransaction, SwapperError> {
    Ok(evm_builder::build_forward_erc20_transaction(Address::from_str(HYPEREVM_USDC_TOKEN_ID)?, deposit_call, "0"))
}

fn build_swap_forward_transaction(route: &MayanMonoChainQuote, deposit_call: &EvmForwarderProtocolCall) -> Result<EvmTransaction, SwapperError> {
    let min_middle_amount = fractional_amount::<U256>(&route.min_amount_out, CCTP_TOKEN_DECIMALS)?;
    let swap = EvmSwapForwardData::new(
        route.evm_swap_router_address.as_deref().ok_or(SwapperError::InvalidRoute)?,
        route.evm_swap_router_calldata.as_deref().ok_or(SwapperError::InvalidRoute)?,
        HYPEREVM_USDC_TOKEN_ID,
        min_middle_amount,
    )?;

    if route.from_token.contract.eq_ignore_ascii_case(EVM_ZERO_ADDRESS) {
        return Ok(evm_builder::build_swap_and_forward_eth_transaction(deposit_call, swap, deposit_call.amount_in, deposit_call.amount_in.to_string()));
    }

    Ok(evm_builder::build_swap_and_forward_erc20_transaction(Address::from_str(&route.from_token.contract)?, deposit_call, swap, "0"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{QuoteRequest, SwapperQuoteAsset, alien::mock::ProviderMock, mayan::constants::MAYAN_FORWARDER, testkit::mock_quote};
    use alloy_primitives::address;
    use num_bigint::BigUint;
    use primitives::{
        asset_constants::{HYPERCORE_SPOT_USDC_ASSET_ID, HYPEREVM_USDC_ASSET_ID},
        decode_hex,
        hex::encode_with_0x,
        swap::{ApprovalData, EVM_REFERRAL_ADDRESS},
    };

    #[tokio::test]
    async fn test_build_quote_data() {
        let recipient = address!("0x1111111111111111111111111111111111111111");
        let request = QuoteRequest {
            destination_address: recipient.to_string(),
            value: BigUint::from(10_000_000u64),
            ..mock_quote(SwapperQuoteAsset::from(HYPEREVM_USDC_ASSET_ID.clone()), SwapperQuoteAsset::from(HYPERCORE_SPOT_USDC_ASSET_ID.clone()))
        };
        let rpc_provider = Arc::new(ProviderMock::mock_json_rpc_result(&encode_with_0x(&U256::ZERO.to_be_bytes::<32>())));

        let data = build_quote_data(&Quote::mock_with_request(&request), &MayanMonoChainQuote::mock(), rpc_provider).await.unwrap();
        let forward = evm_builder::MayanForwarder::forwardERC20Call::abi_decode(&decode_hex(&data.data).unwrap()).unwrap();
        let deposit = MayanHyperCoreDeposit::depositToHyperCoreCall {
            tokenIn: address!("0xb88339CB7199b77E23DB6E890353E22632Ba630f"),
            amountIn: U256::from(10_000_000u64),
            referrerBps: 50,
            referrerAddr: EVM_REFERRAL_ADDRESS.parse().unwrap(),
            destAddr: recipient,
            destDex: 65535,
        };

        assert_eq!((data.to.as_str(), data.value), (MAYAN_FORWARDER, BigUint::ZERO));
        assert_eq!(data.approval, Some(ApprovalData::make(HYPEREVM_USDC_TOKEN_ID, MAYAN_FORWARDER, BigUint::from(10_000_000u64), true)));
        assert_eq!(
            forward,
            evm_builder::MayanForwarder::forwardERC20Call {
                tokenIn: deposit.tokenIn,
                amountIn: deposit.amountIn,
                permitParams: Default::default(),
                mayanProtocol: address!("0xd788230d2d3d5460b030cc4f21f17250276399d1"),
                protocolData: deposit.abi_encode().into(),
            }
        );
    }
}
