use super::{
    AppFee, DepositMode, NearIntentsClient, NearIntentsExplorer, QuoteRequest as NearQuoteRequest, QuoteResponse, SwapType, auto_quote_time_chains, chain, deposit_memo_chains, get_asset_id_from_near_asset, get_near_asset_id,
    model::{DEFAULT_WAIT_TIME_MS, DEPOSIT_TYPE_ORIGIN, RECIPIENT_TYPE_DESTINATION, SwapTransaction},
    supported_assets,
};
use crate::{
    ProviderType, Quote, QuoteDataInput, QuoteRequest, RpcClient, RpcProvider, SwapAmountMode, SwapResult, SwapResultRequest, Swapper, SwapperChainAsset, SwapperError, SwapperProvider, SwapperQuoteAsset, SwapperQuoteData,
    cross_chain::VaultAddresses,
    fees::{DEFAULT_REFERRER, bps_of, default_referral_fees, value_before_bps},
    near_intents::client::{base_url, explorer_url},
};
use async_trait::async_trait;
use gem_evm::address::ethereum_address_checksum;
use num_bigint::BigUint;
use num_traits::Zero;
use primitives::{
    AssetId, Chain, DateTime, HOUR, OptionStringExt, TransactionAssetValue, TransactionSwapMetadata,
    swap::{NEAR_REFERRAL_ADDRESS, SwapFailureReason, SwapStatus},
};
use std::str::FromStr;
use std::time::Duration;
use std::{fmt::Debug, sync::Arc};

const DEFAULT_DEADLINE: Duration = HOUR;
const SLOW_DEPOSIT_DEADLINE: Duration = HOUR.saturating_mul(2);
const APP_FEE_SPLIT: u32 = 2;

pub const TREASURY_ADDRESSES: [(Chain, &str); 17] = [
    (Chain::Ethereum, "0x2CfF890f0378a11913B6129B2E97417a2c302680"),
    (Chain::Monad, "0x233c5370CCfb3cD7409d9A3fb98ab94dE94Cb4Cd"),
    (Chain::Bitcoin, "1C6XJtNXiuXvk4oUAVMkKF57CRpaTrN5Ra"),
    (Chain::BitcoinCash, "1LxByjYMdnogW9Nc73srT4NCbS8oPVaXvZ"),
    (Chain::Doge, "DRmCnxzL9U11EJzLmWkm2ikaZikPFbLuQD"),
    (Chain::Dash, "XxA9DbXaFpF4GFY8KUNX7eAxhZPsWtcKhc"),
    (Chain::Litecoin, "LQjEMkuiA2pCwFeUPwsu6ktzUubBVLsahX"),
    (Chain::Zcash, "t1Ku2KLyndDPsR32jwnrTMd3yvi9tfFP8ML"),
    (Chain::Near, "intents.near"),
    (Chain::Solana, "HWjmoUNYckccg9Qrwi43JTzBcGcM1nbdAtATf9GXmz16"),
    (Chain::Ton, "UQAfoBd_f0pIvNpUPAkOguUrFWpGWV9TWBeZs_5TXE95_trZ"),
    (Chain::Stellar, "GDJ4JZXZELZD737NVFORH4PSSQDWFDZTKW3AIDKHYQG23ZXBPDGGQBJK"),
    (Chain::Sui, "0x00ea18889868519abd2f238966cab9875750bb2859ed3a34debec37781520138"),
    (Chain::Aptos, "0xd1a1c1804e91ba85a569c7f018bb7502d2f13d4742d2611953c9c14681af6446"),
    (Chain::Tron, "TX5XiRXdyz7sdFwF5mnhT1QoGCpbkncpke"),
    (Chain::Xrp, "r9R8jciZBYGq32DxxQrBPi5ysZm67iQitH"),
    (Chain::Cardano, "addr1v8wfpcg4qfhmnzprzysj6j9c53u5j56j8rvhyjp08s53s6g07rfjm"),
];

#[derive(Debug)]
pub struct NearIntents<C>
where
    C: gem_client::Client + Clone + Send + Sync + Debug + 'static,
{
    provider: ProviderType,
    client: NearIntentsClient<C>,
    explorer: NearIntentsExplorer<C>,
    supported_assets: Vec<SwapperChainAsset>,
}

impl NearIntents<RpcClient> {
    pub fn new(rpc_provider: Arc<dyn RpcProvider>) -> Self {
        let client = NearIntentsClient::new(RpcClient::new(base_url(), rpc_provider.clone()), None);
        let explorer = NearIntentsExplorer::new(RpcClient::new(explorer_url(), rpc_provider));
        Self::with_clients(client, explorer)
    }
}

impl<C> NearIntents<C>
where
    C: gem_client::Client + Clone + Send + Sync + Debug + 'static,
{
    fn with_clients(client: NearIntentsClient<C>, explorer: NearIntentsExplorer<C>) -> Self {
        Self {
            provider: ProviderType::new(SwapperProvider::NearIntents),
            client,
            explorer,
            supported_assets: supported_assets(),
        }
    }

    fn build_app_fee() -> AppFee {
        let fee = default_referral_fees().near;
        AppFee {
            recipient: fee.address,
            fee: fee.bps * APP_FEE_SPLIT,
        }
    }

    fn build_quote_request(request: &QuoteRequest, dry: bool) -> Result<NearQuoteRequest, SwapperError> {
        let origin_asset = get_near_asset_id(&request.from_asset)?;
        let destination_asset = get_near_asset_id(&request.to_asset)?;
        let deposit_mode = Self::deposit_mode(&request.from_asset);
        let from_chain = request.from_asset.asset_id().chain;
        let to_chain = request.to_asset.asset_id().chain;
        if !chain::supports_destination(to_chain) {
            return Err(SwapperError::NotSupportedAsset);
        }
        let quote_waiting_time_ms = Some(Self::quote_waiting_time(from_chain, to_chain));

        let deadline = (DateTime::now() + Self::get_deadline_by_chain(from_chain).max(Self::get_deadline_by_chain(to_chain))).to_string();
        Ok(NearQuoteRequest {
            origin_asset,
            destination_asset,
            amount: request.value.to_string(),
            referral: DEFAULT_REFERRER.to_string(),
            recipient: request.destination_address.clone(),
            swap_type: chain::swap_type(from_chain),
            slippage_tolerance: request.options.slippage.bps,
            app_fees: Some(vec![Self::build_app_fee()]),
            deposit_type: DEPOSIT_TYPE_ORIGIN.to_string(),
            refund_to: request.wallet_address.clone(),
            refund_type: DEPOSIT_TYPE_ORIGIN.to_string(),
            recipient_type: RECIPIENT_TYPE_DESTINATION.to_string(),
            deadline,
            quote_waiting_time_ms,
            dry,
            deposit_mode,
        })
    }

    fn map_transaction_status(status: &str) -> SwapStatus {
        match status {
            "SWAP_COMPLETED" | "SWAP_COMPLETED_TX" | "SUCCESS" => SwapStatus::Completed,
            "REFUNDED" | "SWAP_REFUNDED" => SwapStatus::Refunded,
            "SWAP_FAILED" | "FAILED" | "SWAP_LIQUIDITY_TIMEOUT" | "SWAP_RISK_FAILED" => SwapStatus::Failed,
            "PENDING_DEPOSIT" => SwapStatus::AwaitingDeposit,
            "KNOWN_DEPOSIT_TX" | "INCOMPLETE_DEPOSIT" | "PROCESSING" => SwapStatus::Pending,
            _ => SwapStatus::Pending,
        }
    }

    fn map_failure_reason(reason: &str) -> SwapFailureReason {
        match reason {
            "AMOUNT_LESS_THAN_MIN_AMOUNT_OUT" => SwapFailureReason::Slippage,
            "AMOUNT_LESS_THAN_MIN_WITHDRAWABLE" => SwapFailureReason::BelowMinimum,
            "INTENT_SUBMIT_FAILED" => SwapFailureReason::ExecutionFailed,
            "NO_LIQUIDITY" => SwapFailureReason::NoLiquidity,
            "QUOTE_EXPIRED" => SwapFailureReason::Expired,
            _ => SwapFailureReason::Other(reason.to_string()),
        }
    }

    fn swap_result(transaction: &SwapTransaction) -> SwapResult {
        let status = match Self::map_transaction_status(&transaction.status) {
            SwapStatus::Completed if transaction.destination_chain_tx_hashes.is_empty() => SwapStatus::Pending,
            status => status,
        };
        let metadata = Self::build_swap_metadata(transaction, &status);
        SwapResult {
            metadata,
            reason: transaction.refund_reason.as_deref().map(Self::map_failure_reason),
            ..SwapResult::from(status)
        }
        .with_payout(transaction.destination_chain_tx_hashes.last().cloned())
    }

    fn build_swap_metadata(transaction: &SwapTransaction, status: &SwapStatus) -> Option<TransactionSwapMetadata> {
        let from_asset = get_asset_id_from_near_asset(&transaction.origin_asset)?;
        let from_value = Self::non_zero_value(&transaction.amount_in)?;
        let to_asset = get_asset_id_from_near_asset(&transaction.destination_asset)?;
        let to_value = Self::non_zero_value(&transaction.amount_out)?;
        let referral_fee = Self::referral_fee(transaction, &from_asset, &from_value).filter(|_| status.charges_referral_fee());
        let refund = Self::refund(transaction, &from_asset);
        Some(
            TransactionSwapMetadata::new(from_asset, from_value, to_asset, to_value, SwapperProvider::NearIntents)
                .with_referral_fee(referral_fee)
                .with_refund(refund),
        )
    }

    fn refund(transaction: &SwapTransaction, from_asset: &AssetId) -> Option<TransactionAssetValue> {
        let value = Self::non_zero_value(transaction.refunded_amount.as_deref()?)?;
        Some(TransactionAssetValue::new(from_asset.clone(), value))
    }

    fn non_zero_value(amount: &str) -> Option<BigUint> {
        BigUint::from_str(amount).ok().filter(|value| !value.is_zero())
    }

    fn referral_fee(transaction: &SwapTransaction, from_asset: &AssetId, from_value: &BigUint) -> Option<TransactionAssetValue> {
        let app_fee = transaction.app_fees.iter().find(|app_fee| app_fee.recipient.eq_ignore_ascii_case(NEAR_REFERRAL_ADDRESS) && app_fee.fee > 0)?;
        Some(TransactionAssetValue {
            asset_id: from_asset.clone(),
            value: bps_of(from_value, app_fee.fee),
        })
    }

    fn deposit_mode(asset: &SwapperQuoteAsset) -> DepositMode {
        if deposit_memo_chains().contains(&asset.asset_id().chain) { DepositMode::Memo } else { DepositMode::Simple }
    }

    fn quote_waiting_time(from_chain: Chain, to_chain: Chain) -> u32 {
        if auto_quote_time_chains().contains(&from_chain) || auto_quote_time_chains().contains(&to_chain) {
            0
        } else {
            DEFAULT_WAIT_TIME_MS
        }
    }

    fn get_deadline_by_chain(chain: Chain) -> Duration {
        match chain {
            Chain::Bitcoin | Chain::BitcoinCash | Chain::Ton => SLOW_DEPOSIT_DEADLINE,
            _ => DEFAULT_DEADLINE,
        }
    }

    fn deposit_recipient(from_asset: &SwapperQuoteAsset, deposit_address: String, deposit_memo: Option<String>) -> Result<(String, Option<String>), SwapperError> {
        match from_asset.chain() {
            Chain::HyperCore => Ok((ethereum_address_checksum(&deposit_address)?, None)),
            _ => Ok((deposit_address, deposit_memo)),
        }
    }

    async fn request_quote(&self, request: &NearQuoteRequest) -> Result<QuoteResponse, SwapperError> {
        let response = self.client.get_quote(request).await.map_err(|error| map_quote_error(error, request))?;
        validate_minimum_output(&response.quote.amount_out, &response.quote.min_amount_out)?;
        Ok(response)
    }
}

fn validate_minimum_output(amount_out: &BigUint, min_amount_out: &BigUint) -> Result<(), SwapperError> {
    match min_amount_out > amount_out {
        true => Err(SwapperError::ComputeQuoteError("Near Intents returned an invalid minimum output".into())),
        false => Ok(()),
    }
}

fn map_quote_error(error: SwapperError, request: &NearQuoteRequest) -> SwapperError {
    error.map_min_amount(|min_amount| {
        let minimum = min_amount.parse::<BigUint>().ok()?;
        Some(
            match request.swap_type {
                SwapType::ExactInput => minimum,
                SwapType::FlexInput => value_before_bps(minimum, request.slippage_tolerance),
            }
            .to_string(),
        )
    })
}

#[async_trait]
impl<C> Swapper for NearIntents<C>
where
    C: gem_client::Client + Clone + Send + Sync + Debug + 'static,
{
    fn provider(&self) -> &ProviderType {
        &self.provider
    }

    fn supported_assets(&self) -> Vec<SwapperChainAsset> {
        self.supported_assets.clone()
    }

    fn amount_mode(&self, _request: &QuoteRequest) -> SwapAmountMode {
        SwapAmountMode::Flexible
    }

    async fn get_quote(&self, request: &QuoteRequest) -> Result<Quote, SwapperError> {
        let quote_request = Self::build_quote_request(request, true)?;
        let response = self.request_quote(&quote_request).await?;

        let eta = response.quote.time_estimate;
        let min_amount_in = BigUint::from_str(&response.quote.min_amount_in.to_string()).map_err(SwapperError::compute_quote_error)?;
        let amount_out = BigUint::from_str(&response.quote.amount_out.to_string()).map_err(SwapperError::compute_quote_error)?;
        let from_value = match quote_request.swap_type {
            SwapType::ExactInput if response.quote.amount_in > request.value => return Err(SwapperError::InvalidRoute),
            SwapType::ExactInput => response.quote.amount_in,
            SwapType::FlexInput => request.value.clone(),
        };
        Ok(Quote {
            from_value,
            min_from_value: Some(min_amount_in),
            ..Quote::from_route(request, &self.provider, amount_out, request.options.slippage.bps, &quote_request, Some(eta))?
        })
    }

    async fn get_quote_data(&self, quote: &Quote, _data: QuoteDataInput) -> Result<SwapperQuoteData, SwapperError> {
        let route = quote.data.routes.first().ok_or(SwapperError::InvalidRoute)?;
        let mut quote_request: NearQuoteRequest = serde_json::from_str(&route.route_data)?;
        let request_deposit_mode = quote_request.deposit_mode.clone();
        quote_request.dry = false;

        let near_quote = self.request_quote(&quote_request).await?.quote;

        let deposit_address = near_quote.deposit_address.ok_or_else(|| SwapperError::ComputeQuoteError("Missing depositAddress in Near Intents response".into()))?;
        let deposit_mode = near_quote
            .deposit_mode
            .or(Some(request_deposit_mode))
            .ok_or_else(|| SwapperError::ComputeQuoteError("Near Intents response missing deposit mode".into()))?;
        let from_asset = &quote.request.from_asset;

        let memo_required = deposit_memo_chains().contains(&from_asset.asset_id().chain);
        let deposit_memo = near_quote.deposit_memo.non_empty();

        if memo_required && deposit_mode != DepositMode::Memo {
            return Err(SwapperError::ComputeQuoteError("Near Intents Stellar deposits require a memo".into()));
        }
        if memo_required && deposit_memo.is_none() {
            return Err(SwapperError::ComputeQuoteError("Near Intents Stellar deposit missing memo".into()));
        }

        let (to, memo) = Self::deposit_recipient(from_asset, deposit_address, deposit_memo)?;

        Ok(SwapperQuoteData::new_transfer(to, near_quote.amount_in, memo))
    }

    async fn get_swap_result(&self, request: &SwapResultRequest) -> Result<SwapResult, SwapperError> {
        let deposit = match &request.deposit_address {
            Some(deposit_address) => self.client.get_status(deposit_address, request.deposit_memo.as_deref()).await?,
            None => None,
        };
        let transaction = match deposit {
            Some(transaction) => Some(transaction),
            None => self.explorer.search_transaction(&request.transaction_hash).await?,
        };
        let Some(transaction) = transaction else {
            return Ok(SwapResult::awaiting_deposit());
        };

        Ok(Self::swap_result(&transaction))
    }

    async fn get_vault_addresses(&self) -> Result<VaultAddresses, SwapperError> {
        Ok(VaultAddresses {
            deposit: vec![],
            send: TREASURY_ADDRESSES.iter().map(|(_, address)| address.to_string()).collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::mock_quote;
    use crate::{
        SwapperError, SwapperQuoteAsset,
        alien::mock::ProviderMock,
        near_intents::{
            model::{ExplorerTransaction, StatusResponse},
            testkit::mock_hypercore_quote_request,
        },
    };
    use gem_client::{ClientError, testkit::MockClient};
    use primitives::{
        AssetId, Chain, TransactionId,
        asset_constants::{BASE_USDC_ASSET_ID, ETHEREUM_USDC_ASSET_ID, ETHEREUM_USDT_ASSET_ID, POLYGON_USDC_ASSET_ID, SMARTCHAIN_USDC_ASSET_ID, TON_USDT_ASSET_ID, TRON_USDT_ASSET_ID},
    };

    fn status(json: &str) -> SwapResult {
        let transactions: Vec<ExplorerTransaction> = serde_json::from_str(json).unwrap();
        NearIntents::<RpcClient>::swap_result(&transactions[0].swap)
    }

    fn deposit_status(json: &str) -> SwapResult {
        let response: StatusResponse = serde_json::from_str(json).unwrap();
        NearIntents::<RpcClient>::swap_result(&response.into())
    }

    #[test]
    fn swap_result_from_deposit_status() {
        let completed = status(include_str!("testdata/tx_status_polygon_usdc_to_litecoin.json"));
        assert_eq!(deposit_status(include_str!("testdata/status_polygon_usdc_to_litecoin.json")), completed);

        let awaiting_deposit = deposit_status(include_str!("testdata/status_polygon_usdc_to_litecoin_pending_deposit.json"));
        assert_eq!(awaiting_deposit.status, SwapStatus::AwaitingDeposit);
        assert_eq!(awaiting_deposit.metadata.unwrap().to.asset_id, AssetId::from_chain(Chain::Litecoin));
    }

    #[test]
    fn swap_result_records_the_refund() {
        let swap = |from: &AssetId, paid: u128, to: &AssetId, received: u128, refunded: u128| {
            TransactionSwapMetadata::new(from.clone(), paid.into(), to.clone(), received.into(), SwapperProvider::NearIntents).with_refund(Some(TransactionAssetValue::new(from.clone(), refunded.into())))
        };

        for (json, status, reason, metadata) in [
            (
                include_str!("testdata/status_ton_to_smartchain_refunded.json"),
                SwapStatus::Refunded,
                Some(SwapFailureReason::NoLiquidity),
                swap(&TON_USDT_ASSET_ID, 6321766, &AssetId::from_chain(Chain::SmartChain), 9690124016594003, 6212779),
            ),
            (
                include_str!("testdata/status_tron_usdt_partial_deposit_refunded.json"),
                SwapStatus::Refunded,
                Some(SwapFailureReason::Expired),
                swap(&TRON_USDT_ASSET_ID, 17500000, &ETHEREUM_USDT_ASSET_ID, 104636436, 16984354),
            ),
            (
                include_str!("testdata/status_smartchain_usdc_to_base_usdc_partially_refunded.json"),
                SwapStatus::Completed,
                None,
                swap(&SMARTCHAIN_USDC_ASSET_ID, 90761322920623498170, &BASE_USDC_ASSET_ID, 89970421, 751319659559366523),
            ),
        ] {
            let result = deposit_status(json);
            assert_eq!((result.status, result.reason, result.metadata), (status, reason, Some(metadata)));
        }
    }

    #[test]
    fn max_quote_keeps_transfer_amount() {
        let mut request = QuoteRequest::mock(Chain::Tron, None);
        request.to_asset = SwapperQuoteAsset::from(AssetId::from_chain(Chain::Near));
        request.value = BigUint::from(37000000u64);
        request.options.use_max_amount = true;

        let quote_request = NearIntents::<RpcClient>::build_quote_request(&request, true).unwrap();

        assert_eq!(quote_request.amount, "37000000");
    }

    #[tokio::test]
    async fn test_hypercore_quote_data() {
        let provider = NearIntents::new(Arc::new(ProviderMock::new(include_str!("testdata/quote_hypercore_to_ethereum_usdc.json").to_string())));
        let quote = provider.get_quote(&mock_hypercore_quote_request()).await.unwrap();
        let data = provider.get_quote_data(&quote, QuoteDataInput::None).await.unwrap();

        assert_eq!(quote.from_value, BigUint::from(10002430500_u64));
        assert_eq!(data, SwapperQuoteData::new_transfer("0x1085c5f70F7F7591D97da281A64688385455c2bD".into(), BigUint::from(10002430500_u64), None));
    }

    #[tokio::test]
    async fn test_hypercore_quote_never_pays_more_than_requested() {
        let provider = NearIntents::new(Arc::new(ProviderMock::new(include_str!("testdata/quote_hypercore_to_ethereum_usdc.json").to_string())));
        let mut request = mock_hypercore_quote_request();
        request.value = BigUint::from(10002430499_u64);

        assert_eq!(provider.get_quote(&request).await.err(), Some(SwapperError::InvalidRoute));
    }

    #[test]
    fn test_slow_deposit_quote_deadline_is_two_hours() {
        for (from_chain, to_chain) in [(Chain::Bitcoin, Chain::Litecoin), (Chain::Litecoin, Chain::Bitcoin), (Chain::BitcoinCash, Chain::SmartChain), (Chain::Ton, Chain::SmartChain)] {
            let mut request = QuoteRequest::mock(from_chain, None);
            request.to_asset = SwapperQuoteAsset::from(AssetId::from_chain(to_chain));
            let earliest_deadline = DateTime::now() + Duration::from_hours(2);

            let quote_request = NearIntents::<RpcClient>::build_quote_request(&request, true).unwrap();
            let latest_deadline = DateTime::now() + Duration::from_hours(2);
            let deadline = DateTime::parse_rfc3339(&quote_request.deadline).unwrap();

            assert!(deadline >= earliest_deadline);
            assert!(deadline <= latest_deadline);
        }
    }

    #[test]
    fn swap_result_avax_to_smartchain() {
        let result = status(include_str!("testdata/tx_status_avax_to_smartchain.json"));

        assert_eq!(
            result,
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    AssetId::from_chain(Chain::AvalancheC),
                    BigUint::from(28000000000000000u64),
                    AssetId::from_chain(Chain::SmartChain),
                    BigUint::from(399605209991817u64),
                    SwapperProvider::NearIntents
                )),
                payout_transaction_id: Some(TransactionId::new(Chain::SmartChain, "0x99e026548446c0442d866b0507590b59e02b1c4bf82f90c10301c9864f206041".to_string())),
                ..SwapResult::from(SwapStatus::Completed)
            }
        );
    }

    #[test]
    fn swap_result_success_waits_for_the_payout_transaction() {
        let transactions: Vec<ExplorerTransaction> = serde_json::from_str(include_str!("testdata/tx_status_avax_to_smartchain.json")).unwrap();
        let undelivered = SwapTransaction {
            destination_chain_tx_hashes: vec![],
            ..transactions.into_iter().next().unwrap().swap
        };

        assert_eq!(
            NearIntents::<RpcClient>::swap_result(&undelivered).status,
            SwapStatus::Pending,
            "SUCCESS without a destination transaction is not delivered yet"
        );
    }

    #[test]
    fn swap_result_referral_fee() {
        let metadata = status(include_str!("testdata/tx_status_polygon_usdc_to_litecoin.json")).metadata.unwrap();

        assert_eq!(metadata.from.asset_id, POLYGON_USDC_ASSET_ID.clone());
        assert_eq!(metadata.from.value, BigUint::from(70000000u64));
        assert_eq!(metadata.to.asset_id, AssetId::from_chain(Chain::Litecoin));
        assert_eq!(metadata.to.value, BigUint::from(101438912u64));
        assert_eq!(
            metadata.referral_fee,
            Some(TransactionAssetValue {
                asset_id: POLYGON_USDC_ASSET_ID.clone(),
                value: BigUint::from(175000u64),
            })
        );
    }

    #[test]
    fn swap_result_solana_to_bitcoin() {
        let result = status(include_str!("testdata/tx_status_solana_to_bitcoin.json"));

        assert_eq!(
            result,
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    AssetId::from_chain(Chain::Solana),
                    BigUint::from(646605458u64),
                    AssetId::from_chain(Chain::Bitcoin),
                    BigUint::from(69086u64),
                    SwapperProvider::NearIntents
                )),
                ..SwapResult::from(SwapStatus::Pending)
            }
        );
    }

    #[test]
    fn swap_result_pending_deposit_without_amounts() {
        let result = status(include_str!("testdata/tx_status_solana_to_arbitrum_pending_deposit.json"));

        assert_eq!(result, SwapResult::awaiting_deposit());
    }

    #[test]
    fn swap_result_ton_to_smartchain_refunded() {
        let result = status(include_str!("testdata/tx_status_ton_to_smartchain_refunded.json"));

        assert_eq!(
            result,
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    TON_USDT_ASSET_ID.clone(),
                    BigUint::from(6321766u64),
                    AssetId::from_chain(Chain::SmartChain),
                    BigUint::from(9690124016594003u64),
                    SwapperProvider::NearIntents
                )),
                ..SwapResult::from(SwapStatus::Refunded)
            }
        );
    }

    #[test]
    fn swap_result_refunded_without_referral_fee() {
        let result = status(include_str!("testdata/tx_status_tron_to_litecoin_refunded_app_fee.json"));

        assert_eq!(result.status, SwapStatus::Refunded);
        assert_eq!(result.reason, Some(SwapFailureReason::NoLiquidity));
        assert_eq!(result.metadata.unwrap().referral_fee, None);
    }

    #[test]
    fn map_transaction_status_values() {
        let map = NearIntents::<RpcClient>::map_transaction_status;

        assert_eq!(map("SUCCESS"), SwapStatus::Completed);
        assert_eq!(map("SWAP_COMPLETED"), SwapStatus::Completed);
        assert_eq!(map("SWAP_COMPLETED_TX"), SwapStatus::Completed);

        assert_eq!(map("FAILED"), SwapStatus::Failed);
        assert_eq!(map("SWAP_FAILED"), SwapStatus::Failed);
        assert_eq!(map("REFUNDED"), SwapStatus::Refunded);
        assert_eq!(map("SWAP_REFUNDED"), SwapStatus::Refunded);
        assert_eq!(map("SWAP_LIQUIDITY_TIMEOUT"), SwapStatus::Failed);
        assert_eq!(map("SWAP_RISK_FAILED"), SwapStatus::Failed);

        assert_eq!(map("PENDING_DEPOSIT"), SwapStatus::AwaitingDeposit);
        assert_eq!(map("PROCESSING"), SwapStatus::Pending);
        assert_eq!(map("KNOWN_DEPOSIT_TX"), SwapStatus::Pending);
        assert_eq!(map("INCOMPLETE_DEPOSIT"), SwapStatus::Pending);
        assert_eq!(map("UNKNOWN_STATUS"), SwapStatus::Pending);
    }

    #[tokio::test]
    async fn test_get_quote_reads_the_minimum_of_a_refused_quote() {
        let refusing = |body: &'static str| {
            let client = MockClient::new().with_post(move |_, _| Err(ClientError::Http { status: 400, body: body.into() }));
            NearIntents::with_clients(NearIntentsClient::new(client.clone(), None), NearIntentsExplorer::new(client))
        };
        let quote_error = |message: &str| SwapperError::ComputeQuoteError(format!("Near Intents quote error: {message}"));
        let bridge_minimum = include_str!("testdata/quote_error_bridge_minimum.json");
        let request = mock_hypercore_quote_request();

        for (body, expected) in [
            (bridge_minimum, SwapperError::InputAmountError { min_amount: Some("300001".into()) }),
            (include_str!("testdata/quote_error_swap_limit.json"), SwapperError::InputAmountError { min_amount: None }),
            (include_str!("testdata/quote_error_no_liquidity.json"), quote_error("No liquidity available")),
            (include_str!("testdata/quote_error_pair_not_available.json"), quote_error("Quoting for this pair is not available")),
            (include_str!("testdata/quote_error_invalid_request.json"), quote_error("slippageTolerance must not be greater than 10000")),
            (r#"{"message":"Amount is too low for bridge, try at least $5"}"#, SwapperError::InputAmountError { min_amount: None }),
            ("Bad Gateway", SwapperError::ComputeQuoteError("HTTP error: status 400".into())),
        ] {
            assert_eq!(refusing(body).get_quote(&request).await, Err(expected));
        }

        let mut flexible = mock_quote(SwapperQuoteAsset::from(ETHEREUM_USDC_ASSET_ID.clone()), SwapperQuoteAsset::from(AssetId::from_chain(Chain::Near)));
        flexible.options.slippage.bps = 100;
        assert_eq!(
            refusing(bridge_minimum).get_quote(&flexible).await,
            Err(SwapperError::InputAmountError { min_amount: Some("303032".into()) }),
            "a flexible input is measured after its 1% slippage"
        );
    }

    #[test]
    fn test_validate_minimum_output() {
        assert_eq!(validate_minimum_output(&120_978_u32.into(), &119_768_u32.into()), Ok(()));
        assert_eq!(validate_minimum_output(&100_u32.into(), &100_u32.into()), Ok(()));
        assert_eq!(
            validate_minimum_output(&100_u32.into(), &101_u32.into()),
            Err(SwapperError::ComputeQuoteError("Near Intents returned an invalid minimum output".into()))
        );
    }
}

#[cfg(all(test, feature = "swap_integration_tests"))]
mod swap_integration_tests {
    use super::*;
    use crate::near_intents::assets::NEAR_INTENTS_BTC_NATIVE;
    use crate::near_intents::testkit::mock_hypercore_quote_request;
    use crate::{QuoteDataInput, SwapperQuoteAsset, models::Options};
    use gem_reqwest::NativeProvider;
    use primitives::{
        AssetId, Chain, TransactionId,
        asset_constants::{ARBITRUM_USDC_ASSET_ID, BASE_USDC_ASSET_ID, NEAR_USDT_ASSET_ID},
    };
    use std::sync::Arc;

    #[tokio::test]
    async fn test_near_intents_hypercore_quote() -> Result<(), SwapperError> {
        let provider = NearIntents::new(Arc::new(NativeProvider::new().set_debug(true)));
        let request = mock_hypercore_quote_request();

        let quote = provider.get_quote(&request).await?;
        assert!(quote.from_value <= request.value);
        assert!(quote.to_value > BigUint::ZERO);
        Ok(())
    }

    #[tokio::test]
    async fn test_near_intents_quote() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::new().set_debug(true));
        let provider = NearIntents::new(rpc_provider);

        let options = Options::mock_exact(100);

        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(ARBITRUM_USDC_ASSET_ID.clone()),
            to_asset: SwapperQuoteAsset::from(BASE_USDC_ASSET_ID.clone()),
            wallet_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            destination_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            value: BigUint::from(500000u64),
            options,
        };

        let quote = provider.get_quote(&request).await?;
        assert!(quote.to_value > BigUint::ZERO);

        let quote_data = provider.get_quote_data(&quote, QuoteDataInput::None).await?;
        assert!(!quote_data.to.is_empty());

        Ok(())
    }

    #[tokio::test]
    async fn test_near_intents_near_to_usdt_quote() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::new().set_debug(true));
        let provider = NearIntents::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Near)),
            to_asset: SwapperQuoteAsset::from(NEAR_USDT_ASSET_ID.clone()),
            wallet_address: "test.near".to_string(),
            destination_address: "test.near".to_string(),
            value: BigUint::parse_bytes(b"1000000000000000000000000", 10).unwrap(),
            options: Options::mock_exact(100),
        };

        let quote = provider.get_quote(&request).await?;

        assert!(quote.to_value > BigUint::ZERO);
        Ok(())
    }

    #[tokio::test]
    async fn test_near_intents_bitcoin_quotes() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::new().set_debug(true));
        let provider = NearIntents::new(rpc_provider);

        let from_bitcoin_request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Bitcoin)),
            to_asset: SwapperQuoteAsset::from(BASE_USDC_ASSET_ID.clone()),
            wallet_address: "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh".to_string(),
            destination_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            value: BigUint::from(100000u64),
            options: Options::mock_exact(100),
        };

        let quote = provider.get_quote(&from_bitcoin_request).await?;
        let route = quote.data.routes.first().ok_or(SwapperError::InvalidRoute)?;
        let quote_request: NearQuoteRequest = serde_json::from_str(&route.route_data)?;

        assert_eq!(quote_request.origin_asset, NEAR_INTENTS_BTC_NATIVE);
        assert!(quote.to_value > BigUint::ZERO);

        println!("Near Intents BTC quote: from_value={}, to_value={}, eta={:?}", quote.from_value, quote.to_value, quote.eta_in_seconds);
        println!("Near Intents BTC quote request: {}", route.route_data);

        let to_bitcoin_request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(BASE_USDC_ASSET_ID.clone()),
            to_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Bitcoin)),
            wallet_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            destination_address: "bc1qxy2kgdygjrsqtzq2n0yrf2493p83kkfjhx0wlh".to_string(),
            value: BigUint::from(10000000u64),
            options: Options::mock_exact(100),
        };

        let quote = provider.get_quote(&to_bitcoin_request).await?;
        let route = quote.data.routes.first().ok_or(SwapperError::InvalidRoute)?;
        let quote_request: NearQuoteRequest = serde_json::from_str(&route.route_data)?;

        assert_eq!(quote_request.destination_asset, NEAR_INTENTS_BTC_NATIVE);
        assert!(quote.to_value > BigUint::ZERO);

        println!("Near Intents to BTC quote: from_value={}, to_value={}, eta={:?}", quote.from_value, quote.to_value, quote.eta_in_seconds);
        println!("Near Intents to BTC quote request: {}", route.route_data);

        Ok(())
    }

    #[tokio::test]
    async fn test_near_intents_stellar_requires_memo() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::new().set_debug(true));
        let provider = NearIntents::new(rpc_provider);

        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Stellar)),
            to_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Near)),
            wallet_address: "GBZXN7PIRZGNMHGA3RSSOEV56YXG54FSNTJDGQI3GHDVBKSXRZ5B6KJT".to_string(),
            destination_address: "test.near".to_string(),
            value: BigUint::from(20000000u64),
            options: Options::mock_exact(100),
        };

        let quote = match provider.get_quote(&request).await {
            Ok(quote) => quote,
            Err(SwapperError::ComputeQuoteError(_)) => return Ok(()),
            Err(error) => return Err(error),
        };
        let quote_data = match provider.get_quote_data(&quote, QuoteDataInput::None).await {
            Ok(data) => data,
            Err(SwapperError::TransactionError(_)) => return Ok(()),
            Err(error) => return Err(error),
        };

        assert!(!quote_data.data.is_empty(), "expected deposit memo for Stellar swaps via Near Intents");

        Ok(())
    }

    #[tokio::test]
    async fn test_near_intents_status() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::new().set_debug(true));
        let provider = NearIntents::new(rpc_provider);
        let request = SwapResultRequest {
            deposit_address: Some("18gB9wZz1Q4CzniurLye1KdUUqjWjo3ePr".to_string()),
            ..SwapResultRequest::new(Chain::Bitcoin, "d146c49799a4d936820c57cc7756e84d8a8bed3c1bd14a9004131312688ae717")
        };
        let swap_result = provider.get_swap_result(&request).await?;

        assert_eq!(
            swap_result,
            SwapResult {
                metadata: Some(TransactionSwapMetadata::new(
                    AssetId::from_chain(Chain::Bitcoin),
                    BigUint::from(51_420_000u64),
                    AssetId::from_chain(Chain::Ethereum),
                    BigUint::from(15_522_052_189_488_992_033u128),
                    SwapperProvider::NearIntents,
                )),
                payout_transaction_id: Some(TransactionId::new(Chain::Ethereum, "0x7d296d014169bb7882e126c0746decff34ed89bffecb90215e3cf67fd150064c".to_string())),
                ..SwapResult::from(SwapStatus::Completed)
            }
        );

        Ok(())
    }
}
