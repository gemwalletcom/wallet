use alloy_primitives::{Address, U256};
use alloy_sol_types::SolCall;
use gem_evm::{
    jsonrpc::EthereumRpc,
    uniswap::{
        FeeTier,
        command::SolidlyRoute,
        contracts::solidly::{ISolidlyPool, ISolidlyPoolFactory, ISolidlyRouter},
        deployment::v2::SolidlyDeployment,
        path::TokenPair,
    },
};
use gem_jsonrpc::types::{JsonRpcResponse, JsonRpcResult};
use primitives::decode_hex;

use super::{quote_result::QuoteEstimate, v2::pair::PairReserves};
use crate::{Route, SwapperError};

pub const POOL_TYPES: [FeeTier; 2] = [SolidlyRoute::STABLE, SolidlyRoute::VOLATILE];
const FEE_SCALE: u32 = 100;

pub fn pool_request(solidly: &SolidlyDeployment, pair: &TokenPair) -> EthereumRpc {
    let data = ISolidlyPoolFactory::getPoolCall {
        tokenA: pair.token_in,
        tokenB: pair.token_out,
        stable: SolidlyRoute::from(pair).stable,
    }
    .abi_encode();
    EthereumRpc::call(&solidly.factory.to_checksum(None), data)
}

pub fn quote_request(solidly: &SolidlyDeployment, pairs: &[TokenPair], amount_in: U256) -> EthereumRpc {
    let routes = pairs
        .iter()
        .map(|pair| ISolidlyRouter::Route {
            from: pair.token_in,
            to: pair.token_out,
            stable: SolidlyRoute::from(pair).stable,
            factory: Address::ZERO,
        })
        .collect();
    EthereumRpc::call(&solidly.router.to_checksum(None), ISolidlyRouter::getAmountsOutCall { amountIn: amount_in, routes }.abi_encode())
}

pub fn decode_quote_response(response: &JsonRpcResponse<String>) -> Result<QuoteEstimate, SwapperError> {
    let bytes = decode_hex(&response.result).map_err(SwapperError::compute_quote_error)?;
    let amounts = ISolidlyRouter::getAmountsOutCall::abi_decode_returns(&bytes)?;
    amounts
        .last()
        .copied()
        .filter(|amount_out| !amount_out.is_zero())
        .map(|amount_out| QuoteEstimate { amount_out, gas_estimate: None })
        .ok_or(SwapperError::NoQuoteAvailable)
}

pub fn volatile_pool_requests(solidly: &SolidlyDeployment, token_a: &Address, token_b: &Address) -> [EthereumRpc; 2] {
    let pool = solidly.pool_address(token_a, token_b, false);
    [
        EthereumRpc::call(&pool.to_checksum(None), ISolidlyPool::getReservesCall {}.abi_encode()),
        EthereumRpc::call(&solidly.factory.to_checksum(None), ISolidlyPoolFactory::getFeeCall { pool, stable: false }.abi_encode()),
    ]
}

pub fn decode_volatile_pool(results: &[JsonRpcResult<String>]) -> Option<(PairReserves, u32)> {
    let [JsonRpcResult::Value(reserves), JsonRpcResult::Value(fee)] = results else {
        return None;
    };
    let reserves = ISolidlyPool::getReservesCall::abi_decode_returns(&decode_hex(&reserves.result).ok()?).ok()?;
    let fee = ISolidlyPoolFactory::getFeeCall::abi_decode_returns(&decode_hex(&fee.result).ok()?).ok()?;
    Some((PairReserves::new(reserves.reserve0, reserves.reserve1), u32::try_from(fee).ok()?.checked_mul(FEE_SCALE)?))
}

impl TryFrom<&Route> for SolidlyRoute {
    type Error = SwapperError;

    fn try_from(route: &Route) -> Result<Self, Self::Error> {
        Ok(Self::from(&TokenPair::try_from(route)?))
    }
}
