use std::{ops::RangeInclusive, str::FromStr, sync::Arc};

use alloy_primitives::{Address, B256, U256, keccak256};
use alloy_sol_types::SolValue;
use gem_evm::across::{
    asset::AcrossAsset,
    contracts::V3SpokePoolInterface::{self, ExecutedRelayerRefundRoot},
    deployment::AcrossDeployment,
    deposit::{Deposit, RelayData, parse_deposit},
};
use primitives::{
    Chain, DateTime, TransactionAssetValue, TransactionSwapMetadata,
    swap::{SwapFailureReason, SwapStatus},
};
use serde_serializers::u64_from_str;

use super::asset::supported_asset_for_token;
use crate::{
    SwapResult, SwapperError,
    alien::RpcProvider,
    client_factory::{create_eth_client, create_tron_client},
};

const ACROSS_FILL_STATUS_FILLED: u8 = 2;
const REFUND_SEARCH_SECONDS: u32 = 3 * 60 * 60;

pub(super) async fn get_swap_result(rpc_provider: Arc<dyn RpcProvider>, chain: Chain, transaction_hash: &str) -> Result<SwapResult, SwapperError> {
    let (deposit, block_number) = match source_deposit(rpc_provider.clone(), chain, transaction_hash).await? {
        SourceDeposit::Deposit(deposit, block_number) => (deposit, block_number),
        SourceDeposit::Pending => {
            return Ok(SwapResult::awaiting_deposit());
        }
        SourceDeposit::Failed => {
            return Ok(SwapResult::from(SwapStatus::Failed));
        }
    };

    let metadata = deposit.swap_metadata(supported_asset_for_token);
    if fill_status(rpc_provider.clone(), &deposit).await? == ACROSS_FILL_STATUS_FILLED {
        return Ok(SwapResult {
            metadata,
            ..SwapResult::from(SwapStatus::Completed)
        });
    }
    let is_expired = DateTime::now().timestamp() > i64::from(deposit.relay_data.fill_deadline);
    if !is_expired || !is_repaid(rpc_provider, chain, &deposit, block_number).await? {
        return Ok(SwapResult { metadata, ..SwapResult::pending() });
    }
    Ok(SwapResult {
        metadata: metadata.map(refunded_metadata),
        reason: Some(SwapFailureReason::Expired),
        ..SwapResult::from(SwapStatus::Refunded)
    })
}

fn refunded_metadata(metadata: TransactionSwapMetadata) -> TransactionSwapMetadata {
    let refund = AcrossAsset::refund_asset(&metadata.from.asset_id).map(|asset_id| TransactionAssetValue::new(asset_id, metadata.from.value.clone()));
    metadata.with_refund(refund)
}

async fn is_repaid(rpc_provider: Arc<dyn RpcProvider>, chain: Chain, deposit: &Deposit, deposit_block: u64) -> Result<bool, SwapperError> {
    match chain {
        Chain::Monad | Chain::Tron => return Ok(true),
        _ => {}
    }
    let deployment = AcrossDeployment::deployment_by_chain(&chain).ok_or(SwapperError::NotSupportedChain)?;
    let client = create_eth_client(rpc_provider, chain)?;
    let latest_block = u64_from_str(&client.get_block_number().await.map_err(SwapperError::from)?).map_err(SwapperError::transaction_error)?;
    let blocks = refund_blocks(deposit, deposit_block, latest_block, DateTime::now());
    let refunds = client.get_events::<ExecutedRelayerRefundRoot>(deployment.spoke_pool, blocks).await.map_err(SwapperError::from)?;
    Ok(refunds.iter().any(|refund| deposit.is_repaid_by(refund)))
}

fn refund_blocks(deposit: &Deposit, deposit_block: u64, latest_block: u64, now: DateTime) -> RangeInclusive<u64> {
    let elapsed = u64::try_from(now.timestamp() - i64::from(deposit.quote_timestamp)).unwrap_or_default().max(1);
    let block_at = |seconds: u32| deposit_block + latest_block.saturating_sub(deposit_block) * u64::from(seconds).min(elapsed) / elapsed;
    let deadline = deposit.relay_data.fill_deadline.saturating_sub(deposit.quote_timestamp);
    block_at(deadline)..=block_at(deadline.saturating_add(REFUND_SEARCH_SECONDS))
}

enum SourceDeposit {
    Pending,
    Failed,
    Deposit(Box<Deposit>, u64),
}

impl SourceDeposit {
    fn from_parsed(deposit: Option<Deposit>, block_number: u64) -> Self {
        deposit.map_or(SourceDeposit::Pending, |deposit| SourceDeposit::Deposit(Box::new(deposit), block_number))
    }
}

async fn source_deposit(rpc_provider: Arc<dyn RpcProvider>, chain: Chain, transaction_hash: &str) -> Result<SourceDeposit, SwapperError> {
    let origin_chain_id = chain.network_id_value().ok_or(SwapperError::NotSupportedChain)?;

    if chain == Chain::Tron {
        let Some(receipt) = create_tron_client(rpc_provider)?.get_transaction_receipt(transaction_hash.to_string()).await.map_err(SwapperError::transaction_error)? else {
            return Ok(SourceDeposit::Pending);
        };

        if receipt.is_failed() {
            return Ok(SourceDeposit::Failed);
        }

        let logs = receipt.log.as_deref().unwrap_or_default();
        let entries = logs.iter().filter_map(|log| Some((log.topics.as_deref()?, log.data.as_deref()?)));
        let deposit = parse_deposit(entries, origin_chain_id).map_err(SwapperError::transaction_error)?;
        return Ok(SourceDeposit::from_parsed(deposit, receipt.block_number.unsigned_abs()));
    }

    let Some(receipt) = create_eth_client(rpc_provider, chain)?.get_transaction_receipt(transaction_hash).await.map_err(SwapperError::from)? else {
        return Ok(SourceDeposit::Pending);
    };

    let entries = receipt.logs.iter().map(|log| (log.topics.as_slice(), log.data.as_str()));
    let deposit = parse_deposit(entries, origin_chain_id).map_err(SwapperError::transaction_error)?;
    Ok(SourceDeposit::from_parsed(deposit, receipt.block_number))
}

async fn fill_status(rpc_provider: Arc<dyn RpcProvider>, deposit: &Deposit) -> Result<u8, SwapperError> {
    let destination_chain = Chain::from_chain_id(deposit.destination_chain_id).ok_or(SwapperError::NotSupportedChain)?;
    let deployment = AcrossDeployment::deployment_by_chain(&destination_chain).ok_or(SwapperError::NotSupportedChain)?;
    let relay_hash = relay_hash(&deposit.relay_data, deposit.destination_chain_id);

    let client = create_eth_client(rpc_provider, destination_chain)?;
    let spoke_pool = Address::from_str(deployment.spoke_pool).map_err(SwapperError::transaction_error)?;
    client
        .call_contract(spoke_pool, V3SpokePoolInterface::fillStatusesCall { relayHash: relay_hash })
        .await
        .map_err(SwapperError::transaction_error)
}

fn relay_hash(relay_data: &RelayData, destination_chain_id: u64) -> B256 {
    let relay_data = (
        relay_data.depositor,
        relay_data.recipient,
        relay_data.exclusive_relayer,
        relay_data.input_token,
        relay_data.output_token,
        relay_data.input_amount,
        relay_data.output_amount,
        relay_data.origin_chain_id,
        relay_data.deposit_id,
        relay_data.fill_deadline,
        relay_data.exclusivity_deadline,
        relay_data.message.clone(),
    );
    keccak256((relay_data, U256::from(destination_chain_id)).abi_encode_sequence())
}

#[cfg(test)]
mod tests {
    use alloy_primitives::{Bytes, LogData};
    use alloy_sol_types::{SolCall, SolEvent};
    use gem_evm::across::contracts::V3SpokePoolInterface::FundsDeposited;
    use primitives::{
        AssetId,
        asset_constants::{ARBITRUM_USDC_ASSET_ID, ARBITRUM_WETH_ASSET_ID, ETHEREUM_USDC_ASSET_ID},
        hex::encode_with_0x,
    };
    use serde_json::{Value, json};

    use super::*;
    use crate::{
        across::DEFAULT_FILL_TIMEOUT,
        alien::mock::{Posts, mock_batch_provider},
        eth_address,
    };

    const HOUR: u32 = 60 * 60;
    const DEPOSIT_BLOCK: u64 = 1_000;
    const DEPOSITOR: Address = Address::repeat_byte(1);

    fn mock_log(data: LogData) -> Value {
        json!({ "address": "0x", "topics": data.topics(), "data": data.data })
    }

    fn mock_deposit(input: &AssetId, quote_age: u32) -> FundsDeposited {
        let quote_timestamp = u32::try_from(DateTime::now().timestamp()).unwrap() - quote_age;
        FundsDeposited {
            inputToken: eth_address::parse_asset_id(input).unwrap().into_word(),
            outputToken: eth_address::parse_asset_id(&ETHEREUM_USDC_ASSET_ID).unwrap().into_word(),
            inputAmount: U256::from(5_000),
            outputAmount: U256::from(4_990),
            destinationChainId: U256::from(1),
            depositId: U256::from(7),
            quoteTimestamp: quote_timestamp,
            fillDeadline: quote_timestamp + DEFAULT_FILL_TIMEOUT,
            exclusivityDeadline: 0,
            depositor: DEPOSITOR.into_word(),
            recipient: DEPOSITOR.into_word(),
            exclusiveRelayer: B256::ZERO,
            message: Bytes::new(),
        }
    }

    fn mock_refund(input: &AssetId) -> ExecutedRelayerRefundRoot {
        ExecutedRelayerRefundRoot {
            amountToReturn: U256::ZERO,
            chainId: U256::from(42161),
            refundAmounts: vec![U256::from(900), U256::from(5_000)],
            rootBundleId: 1,
            leafId: 0,
            l2TokenAddress: eth_address::parse_asset_id(input).unwrap(),
            refundAddresses: vec![Address::repeat_byte(9), DEPOSITOR],
            deferredRefunds: false,
            caller: Address::ZERO,
        }
    }

    async fn swap_result(chain: Chain, deposit: FundsDeposited, fill_status: u8, refund: Option<ExecutedRelayerRefundRoot>) -> (SwapResult, Posts) {
        let (provider, posts) = mock_batch_provider(move |request| {
            let result = match request["method"].as_str().unwrap() {
                "eth_getTransactionReceipt" => json!({
                    "gasUsed": "0x1",
                    "blockHash": "0x",
                    "blockNumber": format!("0x{DEPOSIT_BLOCK:x}"),
                    "logs": [mock_log(deposit.encode_log_data())],
                }),
                "eth_call" => json!(encode_with_0x(&V3SpokePoolInterface::fillStatusesCall::abi_encode_returns(&fill_status))),
                "eth_blockNumber" => json!("0xf4240"),
                "eth_getLogs" => json!(refund.iter().map(|refund| mock_log(refund.encode_log_data())).collect::<Vec<_>>()),
                method => panic!("unexpected method: {method}"),
            };
            json!({ "jsonrpc": "2.0", "id": request["id"], "result": result })
        });
        (get_swap_result(Arc::new(provider), chain, "0xdeposit").await.unwrap(), posts)
    }

    #[tokio::test]
    async fn test_an_expired_deposit_is_refunded_only_once_across_paid_it_back() {
        let usdc = &ARBITRUM_USDC_ASSET_ID;
        let status = async |refund: Option<ExecutedRelayerRefundRoot>| swap_result(Chain::Arbitrum, mock_deposit(usdc, 3 * HOUR), 0, refund).await.0;

        let unpaid = status(None).await;
        assert_eq!((unpaid.status, unpaid.reason), (SwapStatus::Pending, None));

        for refund in [
            ExecutedRelayerRefundRoot { deferredRefunds: true, ..mock_refund(usdc) },
            ExecutedRelayerRefundRoot {
                refundAmounts: vec![U256::from(5_000), U256::from(4_999)],
                ..mock_refund(usdc)
            },
            mock_refund(&ARBITRUM_WETH_ASSET_ID),
        ] {
            assert_eq!(status(Some(refund)).await.status, SwapStatus::Pending, "it does not pay this deposit back");
        }

        let paid = status(Some(mock_refund(usdc))).await;
        assert_eq!((paid.status, paid.reason), (SwapStatus::Refunded, Some(SwapFailureReason::Expired)));
        assert_eq!(paid.metadata.unwrap().refund, Some(TransactionAssetValue::new(ARBITRUM_USDC_ASSET_ID.clone(), 5_000u32.into())));
    }

    #[tokio::test]
    async fn test_a_native_deposit_is_refunded_as_its_wrapped_token() {
        let (result, _) = swap_result(Chain::Arbitrum, mock_deposit(&ARBITRUM_WETH_ASSET_ID, 3 * HOUR), 0, Some(mock_refund(&ARBITRUM_WETH_ASSET_ID))).await;
        let metadata = result.metadata.unwrap();

        assert_eq!(metadata.from.asset_id, AssetId::from_chain(Chain::Arbitrum));
        assert_eq!(metadata.refund.unwrap().asset_id, ARBITRUM_WETH_ASSET_ID.clone());
    }

    #[tokio::test]
    async fn test_refunds_are_searched_only_for_an_expired_deposit() {
        let usdc = &ARBITRUM_USDC_ASSET_ID;
        for (chain, quote_age, fill_status, expected, posts) in [
            (Chain::Arbitrum, HOUR, 0, SwapStatus::Pending, vec![1, 1]),
            (Chain::Arbitrum, 3 * HOUR, ACROSS_FILL_STATUS_FILLED, SwapStatus::Completed, vec![1, 1]),
            (Chain::Arbitrum, 3 * HOUR, 0, SwapStatus::Refunded, vec![1, 1, 1, 20]),
            (Chain::Monad, 3 * HOUR, 0, SwapStatus::Refunded, vec![1, 1]),
        ] {
            let (result, requests) = swap_result(chain, mock_deposit(usdc, quote_age), fill_status, Some(mock_refund(usdc))).await;

            assert_eq!(result.status, expected, "{chain}");
            assert_eq!(*requests.lock().unwrap(), posts, "{chain}");
        }
    }

    #[test]
    fn test_refund_blocks_start_at_the_fill_deadline() {
        let event = mock_deposit(&ARBITRUM_USDC_ASSET_ID, 0);
        let log = event.encode_log_data();
        let topics = log.topics().iter().map(B256::to_string).collect::<Vec<_>>();
        let deposit = parse_deposit([(topics.as_slice(), log.data.to_string().as_str())], 42161).unwrap().unwrap();
        let blocks = |hours: u32, latest_block: u64| {
            let now = DateTime::from_timestamp(i64::from(event.quoteTimestamp + hours * HOUR));
            refund_blocks(&deposit, DEPOSIT_BLOCK, latest_block, now)
        };

        assert_eq!(blocks(4, 5_000), 3_000..=5_000, "it ends at the latest block");
        assert_eq!(blocks(10, 11_000), 3_000..=6_000, "it ends three hours after the deadline");
        assert_eq!(blocks(4, DEPOSIT_BLOCK - 1), DEPOSIT_BLOCK..=DEPOSIT_BLOCK, "a node behind the deposit has no blocks to search");
    }
}
