use std::{collections::HashSet, fmt::Debug, sync::Arc, time::Duration};

use alloy_primitives::U256;
use async_trait::async_trait;
use gem_bitcoin::address::zcash_transparent_address;
use gem_client::Client;
use primitives::{
    AssetId, Chain, ChainType, MINUTE,
    swap::{ApprovalData, SwapStatus},
};

use num_bigint::{BigInt, BigUint};

use super::{
    DUST_THRESHOLD_MULTIPLIER, QUOTE_INTERVAL, QUOTE_QUANTITY, THORCHAIN_ROUTERS, UTXO_MEMO_MAX_BYTES,
    asset::{THORChainAsset, value_from, value_to},
    chain::ChainName,
    model::{AsgardVault, InboundAddress, InboundAddressesExt, QuoteSwapRequest, RouteData},
    quote_data_mapper, quote_mapper, swap_mapper,
};
use crate::{
    Contracts, Deployment, ProviderType, Quote, QuoteDataInput, QuoteRequest, RpcClient, RpcProvider, SwapAmountMode, SwapResult, SwapResultRequest, Swapper, SwapperChainAsset, SwapperError, SwapperProvider, SwapperQuoteData,
    approval::check_approval_erc20,
    client_factory::create_rpc_client,
    config::get_swap_proxy_url,
    cross_chain::VaultAddresses,
    fees::{default_referral_fees, subtract_bps},
    route_cache::Cache,
    thorchain::client::ThorChainSwapClient,
};

const INBOUND_ADDRESS_CACHE_TTL: Duration = MINUTE.saturating_mul(5);

#[derive(Debug)]
pub struct ThorChain<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    provider: ProviderType,
    rpc_provider: Arc<dyn RpcProvider>,
    client: ThorChainSwapClient<C>,
    midgard_client: ThorChainSwapClient<C>,
    inbound_address_cache: Cache<(), Vec<InboundAddress>>,
}

impl<C> ThorChain<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    pub fn with_clients(client: ThorChainSwapClient<C>, midgard_client: ThorChainSwapClient<C>, rpc_provider: Arc<dyn RpcProvider>) -> Self {
        Self {
            provider: ProviderType::new(SwapperProvider::Thorchain),
            rpc_provider,
            client,
            midgard_client,
            inbound_address_cache: Cache::new(INBOUND_ADDRESS_CACHE_TTL),
        }
    }

    async fn get_inbound_addresses(&self) -> Result<Vec<InboundAddress>, SwapperError> {
        if let Some(addresses) = self.inbound_address_cache.get(&()) {
            return Ok(addresses);
        }
        let addresses = self.client.get_inbound_addresses().await?;
        self.inbound_address_cache.put((), addresses.clone());
        Ok(addresses)
    }

    fn map_quote_error(&self, error: SwapperError, decimals: u32) -> SwapperError {
        error.map_min_amount(|min| Some(value_to(min, decimals).to_string()))
    }
}

impl ThorChain<RpcClient> {
    pub fn new(rpc_provider: Arc<dyn RpcProvider>) -> Option<Self> {
        let client = ThorChainSwapClient::new(create_rpc_client(rpc_provider.clone(), Chain::Thorchain).ok()?);
        let midgard_client = ThorChainSwapClient::new(RpcClient::new(get_swap_proxy_url("thorchain/midgard"), rpc_provider.clone()));
        Some(Self::with_clients(client, midgard_client, rpc_provider))
    }
}

#[async_trait]
impl<C> Swapper for ThorChain<C>
where
    C: Client + Clone + Send + Sync + std::fmt::Debug + 'static,
{
    fn provider(&self) -> &ProviderType {
        &self.provider
    }

    fn supported_assets(&self) -> Vec<SwapperChainAsset> {
        ChainName::supported()
            .iter()
            .map(|name| SwapperChainAsset::Assets(name.chain(), name.token_assets().into_iter().map(|asset| asset.id).collect()))
            .collect()
    }

    fn amount_mode(&self, request: &QuoteRequest) -> SwapAmountMode {
        match request.from_asset.chain().chain_type() {
            ChainType::Ethereum => SwapAmountMode::Fixed,
            _ => SwapAmountMode::Flexible,
        }
    }

    fn contracts(&self, from_asset: &AssetId) -> Contracts {
        if from_asset.token_id.is_none() {
            return Contracts::default();
        }
        Deployment::contracts(THORCHAIN_ROUTERS, from_asset.chain)
    }

    async fn preload_routes(&self, _from_asset: &AssetId, _to_asset: &AssetId) {
        _ = self.get_inbound_addresses().await;
    }

    async fn get_vault_addresses(&self) -> Result<VaultAddresses, SwapperError> {
        let vaults = self.client.get_asgard_vaults().await?;
        let zcash_addresses = vaults
            .iter()
            .flat_map(|vault| &vault.addresses)
            .filter(|address| ChainName::from_symbol(&address.chain).map(|name| name.chain()) == Some(Chain::Zcash))
            .map(|address| zcash_transparent_address(&address.address).map_err(SwapperError::transaction_error));
        let asgard_addresses = AsgardVault::all_addresses(&vaults).into_iter().map(Ok).chain(zcash_addresses).collect::<Result<HashSet<_>, _>>()?;
        let router_addresses: HashSet<String> = THORCHAIN_ROUTERS.iter().map(|router| router.contract.to_string()).collect();

        let deposit: Vec<String> = asgard_addresses.union(&router_addresses).cloned().collect();
        let send: Vec<String> = asgard_addresses.into_iter().collect();

        Ok(VaultAddresses { deposit, send })
    }

    async fn get_quote(&self, request: &QuoteRequest) -> Result<Quote, SwapperError> {
        let from_asset = THORChainAsset::from_asset_id(&request.from_asset.id).ok_or(SwapperError::NotSupportedAsset)?;
        let to_asset = THORChainAsset::from_asset_id(&request.to_asset.id).ok_or(SwapperError::NotSupportedAsset)?;

        let value = super::asset::value_from(&request.value.to_string(), from_asset.decimals);
        let inbound_addresses = self.get_inbound_addresses().await?;
        let from_inbound_address = inbound_addresses.inbound_address_for_asset(&from_asset)?;
        let to_inbound_address = inbound_addresses.inbound_address_for_asset(&to_asset)?;

        if [from_inbound_address, to_inbound_address].into_iter().flatten().any(|address| !address.is_swap_available()) {
            return Err(SwapperError::NoQuoteAvailable);
        }

        if let Some(address) = from_inbound_address {
            let min_value = min_value(&address.dust_threshold);
            if min_value > value {
                return Err(SwapperError::InputAmountError {
                    min_amount: Some(value_to(&min_value.to_string(), from_asset.decimals).to_string()),
                });
            }
        }

        let fee = default_referral_fees().thorchain;
        let quote = self
            .client
            .get_quote(QuoteSwapRequest {
                from_asset: from_asset.quote_asset_name(),
                to_asset: to_asset.quote_asset_name(),
                amount: value.to_string(),
                affiliate: fee.address,
                affiliate_bps: fee.bps.into(),
                streaming_interval: QUOTE_INTERVAL,
                streaming_quantity: QUOTE_QUANTITY,
                liquidity_tolerance_bps: request.options.slippage.bps,
            })
            .await
            .map_err(|error| self.map_quote_error(error, from_asset.decimals))?;

        if quote.recommended_min_amount_in > value {
            return Err(SwapperError::InputAmountError {
                min_amount: Some(value_to(&quote.recommended_min_amount_in.to_string(), from_asset.decimals).to_string()),
            });
        }

        let routers = self.contracts(&request.from_asset.asset_id()).targets;
        if from_asset.use_evm_router() && !quote.router.as_deref().is_some_and(|router| Deployment::contains(from_asset.chain.chain(), &routers, router)) {
            return Err(SwapperError::InvalidRoute);
        }

        let to_value = super::asset::value_to(&quote.expected_amount_out, to_asset.decimals);
        let inbound_address = RouteData::get_inbound_address(&from_asset, quote.inbound_address.clone())?;
        let route_data = RouteData {
            router_address: quote.router.clone(),
            inbound_address,
        };

        Quote::from_route(
            request,
            self.provider(),
            to_value.magnitude().clone(),
            request.options.slippage.bps,
            &route_data,
            Some(quote_mapper::map_eta_in_seconds(request.to_asset.chain(), quote.total_swap_seconds)),
        )
    }

    async fn get_quote_data(&self, quote: &Quote, _data: QuoteDataInput) -> Result<SwapperQuoteData, SwapperError> {
        let fee = default_referral_fees().thorchain;
        let from_asset = THORChainAsset::from_asset_id(&quote.request.from_asset.id).ok_or(SwapperError::NotSupportedAsset)?;
        let to_asset = THORChainAsset::from_asset_id(&quote.request.to_asset.id).ok_or(SwapperError::NotSupportedAsset)?;
        let memo_asset_name = if to_asset.is_token() { to_asset.quote_asset_name() } else { to_asset.chain.short_name().to_string() };

        let swap_memo = |minimum: &BigUint| to_asset.swap_memo(&memo_asset_name, quote.request.destination_address.clone(), minimum, QUOTE_INTERVAL, QUOTE_QUANTITY, fee.address.clone(), fee.bps);
        let minimum = subtract_bps(value_from(&quote.to_value.to_string(), to_asset.decimals).magnitude(), quote.data.slippage_bps);
        let memo = Some(swap_memo(&minimum))
            .filter(|memo| !from_asset.chain.chain().is_utxo() || memo.len() <= UTXO_MEMO_MAX_BYTES)
            .unwrap_or_else(|| swap_memo(&BigUint::ZERO));

        let route_data: RouteData = quote.route_data()?;
        let value = quote.from_value.clone();

        let approval: Option<ApprovalData> = {
            if from_asset.use_evm_router() {
                let router_address = route_data.router_address.clone().ok_or(SwapperError::InvalidRoute)?;
                let from_amount: U256 = value.to_string().parse().map_err(SwapperError::from)?;
                let token_id = from_asset.token_id.clone().ok_or(SwapperError::NotSupportedAsset)?;
                check_approval_erc20(quote.request.wallet_address.clone(), token_id, router_address, from_amount, self.rpc_provider.clone(), &from_asset.chain.chain()).await?
            } else {
                None
            }
        };

        quote_data_mapper::map_quote_data(&from_asset, &route_data, value, memo, approval)
    }

    async fn get_swap_result(&self, request: &SwapResultRequest) -> Result<SwapResult, SwapperError> {
        let hash = request.transaction_hash.trim_prefix("0x");
        let Some(response) = self.client.get_transaction_status(hash).await? else {
            return Ok(SwapResult::awaiting_deposit());
        };
        let result = swap_mapper::map_swap_result(&response);
        if result.status != SwapStatus::Refunded {
            return Ok(result);
        }
        let reason = self.midgard_client.get_actions(hash).await.ok().and_then(|actions| swap_mapper::map_failure_reason(&actions));
        Ok(SwapResult { reason, ..result })
    }
}

fn min_value(dust_threshold: &BigInt) -> BigInt {
    dust_threshold * DUST_THRESHOLD_MULTIPLIER
}

#[cfg(test)]
mod tests {
    use num_bigint::BigUint;
    use primitives::Chain;
    use primitives::swap::SwapFailureReason;
    use primitives::testkit::zcash_mock::{TEST_ZCASH_TEX_ADDRESS, TEST_ZCASH_TRANSPARENT_ADDRESS};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use super::*;
    use crate::{Options, ProviderData, Route, SwapperQuoteAsset, alien::mock::ProviderMock, testkit::mock_bitcoin_max_quote, testkit::mock_quote};
    use gem_client::testkit::MockClient;
    use primitives::asset_constants::{AVALANCHE_USDC_TOKEN_ID, ETHEREUM_USDC_TOKEN_ID};

    #[test]
    fn test_map_quote_error() {
        let thorchain = ThorChain::mock(MockClient::new());
        let cases = [(18, "6614750000000000"), (8, "661475"), (6, "6614")];

        for (decimals, expected) in cases {
            let error = SwapperError::InputAmountError { min_amount: Some("661475".to_string()) };
            assert_eq!(thorchain.map_quote_error(error, decimals), SwapperError::InputAmountError { min_amount: Some(expected.to_string()) });
        }

        assert_eq!(thorchain.map_quote_error(SwapperError::InputAmountError { min_amount: None }, 18), SwapperError::InputAmountError { min_amount: None });
        assert_eq!(thorchain.map_quote_error(SwapperError::NotSupportedAsset, 18), SwapperError::NotSupportedAsset);
    }

    #[tokio::test]
    async fn test_get_swap_result_errors() {
        for (message, expected) in [
            ("fail to parse tx id: txid error: must be 64 characters (got 87): invalid request", Ok(SwapResult::awaiting_deposit())),
            ("internal error", Err(SwapperError::ComputeQuoteError("internal error".to_string()))),
        ] {
            let thorchain = ThorChain::mock(MockClient::new().with_get(move |_| {
                Err(gem_client::ClientError::Http {
                    status: 400,
                    body: format!(r#"{{"code":3,"message":"{message}","details":[]}}"#).into_bytes(),
                })
            }));

            assert_eq!(thorchain.get_swap_result(&SwapResultRequest::new(Chain::Solana, "hash")).await, expected);
        }
    }

    #[tokio::test]
    async fn test_get_swap_result_keeps_hash_case() {
        for (hash, path) in [("5eHorJQafz", "/thorchain/tx/status/5eHorJQafz"), ("0xab", "/thorchain/tx/status/ab")] {
            let thorchain = ThorChain::mock(MockClient::new().with_get(move |requested| {
                assert_eq!(requested, path);
                Ok(br#"{"stages":{}}"#.to_vec())
            }));

            assert_eq!(thorchain.get_swap_result(&SwapResultRequest::new(Chain::Solana, hash)).await.unwrap(), SwapResult::awaiting_deposit());
        }
    }

    #[tokio::test]
    async fn test_get_swap_result_refund_reason() {
        for (actions, reason) in [
            (Ok(include_bytes!("testdata/actions_refund_price_limit.json").to_vec()), Some(SwapFailureReason::Slippage)),
            (Ok(br#"{"actions":[{"metadata":{"refund":{"reason":"trading halted"}}}]}"#.to_vec()), Some(SwapFailureReason::TradingHalted)),
            (Err(gem_client::ClientError::Timeout), None),
        ] {
            let thorchain = ThorChain::mock(MockClient::new().with_get(move |path| match path {
                "/v2/actions?txid=hash" => actions.clone(),
                _ => Ok(include_bytes!("testdata/tx_status_btc_to_eth_usdc_refund.json").to_vec()),
            }));

            assert_eq!(
                thorchain.get_swap_result(&SwapResultRequest::new(Chain::Bitcoin, "hash")).await.unwrap(),
                SwapResult {
                    reason,
                    ..SwapResult::from(SwapStatus::Refunded)
                }
            );
        }
    }

    #[test]
    fn test_min_value() {
        assert_eq!(min_value(&BigInt::from(10000)), BigInt::from(20000));
        assert_eq!(min_value(&BigInt::from(0)), BigInt::from(0));
        assert_eq!(min_value(&BigInt::from(50000)), BigInt::from(100000));
    }

    #[tokio::test]
    async fn test_zcash_vault_address_aliases() {
        let client = MockClient::new().with_get(|path| {
            assert_eq!(path, "/thorchain/vaults/asgard");
            Ok(include_str!("testdata/asgard_vaults_zcash.json").as_bytes().to_vec())
        });
        let addresses = ThorChain::mock(client).get_vault_addresses().await.unwrap();
        let expected = HashSet::from([TEST_ZCASH_TEX_ADDRESS.to_string(), TEST_ZCASH_TRANSPARENT_ADDRESS.to_string()]);
        assert_eq!(addresses.send.into_iter().collect::<HashSet<_>>(), expected);
        assert_eq!(
            addresses.deposit.into_iter().filter(|address| !THORCHAIN_ROUTERS.iter().any(|router| router.contract == address)).collect::<HashSet<_>>(),
            expected
        );
    }

    #[test]
    fn test_supported_assets_contains_zcash() {
        let provider = Arc::new(ProviderMock::new(String::new()));
        let swapper = ThorChain::new(provider).unwrap();

        let supported = swapper.supported_assets();
        let has_zcash = supported.iter().any(|asset| match asset {
            SwapperChainAsset::Assets(chain, _) => *chain == Chain::Zcash,
            SwapperChainAsset::All(chain) => *chain == Chain::Zcash,
        });

        assert!(has_zcash);
    }

    #[test]
    fn test_amount_mode_fixed_for_evm_flexible_for_deposit_chains() {
        let provider = ThorChain::new(Arc::new(ProviderMock::new(String::new()))).unwrap();

        let bitcoin_request = mock_bitcoin_max_quote(SwapperQuoteAsset::from(Chain::Solana.as_asset_id()));
        assert_eq!(provider.amount_mode(&bitcoin_request), SwapAmountMode::Flexible);

        let mut ethereum_request = mock_bitcoin_max_quote(SwapperQuoteAsset::from(Chain::Solana.as_asset_id()));
        ethereum_request.from_asset = SwapperQuoteAsset::from(Chain::Ethereum.as_asset_id());
        assert_eq!(provider.amount_mode(&ethereum_request), SwapAmountMode::Fixed);
    }

    #[tokio::test]
    async fn test_get_quote_rejects_halted_source_and_destination_chains() {
        let inbound_address_calls = Arc::new(AtomicUsize::new(0));
        let calls = inbound_address_calls.clone();
        let client = MockClient::new().with_get(move |path| {
            calls.fetch_add(1, Ordering::Relaxed);
            assert_eq!(path, "/thorchain/inbound_addresses");
            Ok(include_str!("testdata/inbound_addresses_bsc_halted.json").as_bytes().to_vec())
        });
        let swapper = ThorChain::mock(client);
        let bsc = SwapperQuoteAsset::from(Chain::SmartChain.as_asset_id());
        let bitcoin = SwapperQuoteAsset::from(Chain::Bitcoin.as_asset_id());
        swapper.preload_routes(&bsc.asset_id(), &bitcoin.asset_id()).await;

        let source_error = swapper.get_quote(&mock_quote(bsc.clone(), bitcoin.clone())).await.unwrap_err();
        let destination_error = swapper.get_quote(&mock_quote(bitcoin, bsc)).await.unwrap_err();

        assert_eq!(source_error, SwapperError::NoQuoteAvailable);
        assert_eq!(destination_error, SwapperError::NoQuoteAvailable);
        assert_eq!(inbound_address_calls.load(Ordering::Relaxed), 1);
    }

    async fn quote_data(from: Chain, to: Chain, destination_address: &str, to_value: u64, slippage_bps: u32) -> SwapperQuoteData {
        let swapper = ThorChain::new(Arc::new(ProviderMock::new(String::new()))).unwrap();
        let route_data = RouteData {
            router_address: None,
            inbound_address: "t1Ku2KLyndDPsR32jwnrTMd3yvi9tfFP8ML".to_string(),
        };
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(from.as_asset_id()),
            to_asset: SwapperQuoteAsset::from(to.as_asset_id()),
            wallet_address: "sender".to_string(),
            destination_address: destination_address.to_string(),
            value: BigUint::from(11000000u64),
            options: Options::default(),
        };
        let quote = Quote {
            from_value: BigUint::from(10000000u64),
            min_from_value: None,
            to_value: BigUint::from(to_value),
            data: ProviderData {
                provider: swapper.provider().clone(),
                routes: vec![Route {
                    input: from.as_asset_id(),
                    output: to.as_asset_id(),
                    route_data: serde_json::to_string(&route_data).unwrap(),
                }],
                slippage_bps,
            },
            request,
            eta_in_seconds: None,
        };
        swapper.get_quote_data(&quote, QuoteDataInput::None).await.unwrap()
    }

    #[tokio::test]
    async fn test_get_quote_data_uses_quote_from_value() {
        let data = quote_data(Chain::Zcash, Chain::Bitcoin, "bc1qdestination", 1, 50).await;

        assert_eq!(data.to, "t1Ku2KLyndDPsR32jwnrTMd3yvi9tfFP8ML");
        assert_eq!(data.value, BigUint::from(10000000u64));
        assert_eq!(data.memo, Some("=:b:bc1qdestination:0/1/0:g1:50".to_string()));
    }

    #[tokio::test]
    async fn test_get_quote_data_limits_the_output_to_the_slippage() {
        let destination = "0x1111111111111111111111111111111111111111";

        assert_eq!(
            quote_data(Chain::Bitcoin, Chain::Ethereum, destination, 1_000_000_000_000_000_000, 100).await.memo,
            Some(format!("=:e:{destination}:99000000/1/0:g1:50"))
        );
        assert_eq!(
            quote_data(Chain::Doge, Chain::Bitcoin, "bc1qdestination", 123_456_789, 50).await.memo,
            Some("=:b:bc1qdestination:122839505/1/0:g1:50".to_string())
        );
    }

    #[tokio::test]
    async fn test_get_quote_data_drops_the_limit_when_a_utxo_memo_runs_out_of_room() {
        let taproot = "bc1p5cyxnuxmeuwuvkwfem96lqzszd02n6xdcjrs20cac6yqjjwudpxqkedrcr";

        assert_eq!(quote_data(Chain::Litecoin, Chain::Bitcoin, taproot, 100_000_000, 100).await.memo, Some(format!("=:b:{taproot}:0/1/0:g1:50")));
        assert_eq!(quote_data(Chain::Solana, Chain::Bitcoin, taproot, 100_000_000, 100).await.memo, Some(format!("=:b:{taproot}:99000000/1/0:g1:50")));
    }

    #[tokio::test]
    async fn test_get_quote_sends_the_slippage_as_liquidity_tolerance() {
        let swapper = ThorChain::mock(MockClient::new().with_get(|path| {
            if path == "/thorchain/inbound_addresses" {
                return Ok(include_str!("testdata/inbound_addresses.json").as_bytes().to_vec());
            }
            assert!(path.contains("liquidity_tolerance_bps=250"), "{path}");
            Ok(r#"{"expected_amount_out":"100000","recommended_min_amount_in":"1","inbound_address":"bc1qinbound","fees":{},"total_swap_seconds":600}"#
                .as_bytes()
                .to_vec())
        }));
        let mut request = mock_quote(SwapperQuoteAsset::from(Chain::Bitcoin.as_asset_id()), SwapperQuoteAsset::from(Chain::Ethereum.as_asset_id()));
        request.value = BigUint::from(10_000_000u64);
        request.options.slippage = 250.into();

        let quote = swapper.get_quote(&request).await.unwrap();

        assert_eq!(quote.data.slippage_bps, 250);
    }

    #[test]
    fn test_contracts() {
        let swapper = ThorChain::new(Arc::new(ProviderMock::new(String::new()))).unwrap();

        assert_eq!(
            swapper.contracts(&AssetId::from_token(Chain::Ethereum, ETHEREUM_USDC_TOKEN_ID)),
            Contracts::new(vec!["0xD37BbE5744D730a1d98d8DC97c42F0Ca46aD7146", "0x00dc6100103BC402d490aEE3F9a5560cBd91f1d4"]),
            "the live V4 router and the V6.1 router THORChain will switch to"
        );
        assert_eq!(swapper.contracts(&AssetId::from_token(Chain::AvalancheC, AVALANCHE_USDC_TOKEN_ID)).targets.len(), 2);
        assert_eq!(swapper.contracts(&Chain::Ethereum.as_asset_id()), Contracts::default(), "a coin deposit goes to the vault the network names");
    }

    #[tokio::test]
    async fn test_get_quote_rejects_unknown_router() {
        let swapper = |router: &'static str| {
            ThorChain::mock(MockClient::new().with_get(move |path| {
                if path == "/thorchain/inbound_addresses" {
                    return Ok(include_str!("testdata/inbound_addresses.json").as_bytes().to_vec());
                }
                assert!(path.starts_with("/thorchain/quote/swap"));
                Ok(format!(r#"{{"expected_amount_out":"100000","recommended_min_amount_in":"1","inbound_address":"0x46f3fb8c14006268d153b18000495c8ee858e94b","router":"{router}","fees":{{}},"total_swap_seconds":600}}"#).into_bytes())
            }))
        };
        let mut request = mock_quote(SwapperQuoteAsset::from(AssetId::from_token(Chain::Ethereum, ETHEREUM_USDC_TOKEN_ID)), SwapperQuoteAsset::from(Chain::Bitcoin.as_asset_id()));
        request.value = BigUint::from(1_000_000_000u64);

        let quote = swapper("0xd37bbe5744d730a1d98d8dc97c42f0ca46ad7146").get_quote(&request).await.unwrap();
        let route_data: RouteData = quote.route_data().unwrap();
        assert_eq!(route_data.router_address.as_deref(), Some("0xd37bbe5744d730a1d98d8dc97c42f0ca46ad7146"));
        assert_eq!(swapper("0x0000000000000000000000000000000000000001").get_quote(&request).await.unwrap_err(), SwapperError::InvalidRoute);
    }
}

#[cfg(all(test, feature = "swap_integration_tests"))]
mod swap_integration_tests {
    use super::*;
    use crate::{SwapperQuoteAsset, testkit::mock_quote};
    use gem_reqwest::NativeProvider;
    use num_bigint::BigUint;
    use primitives::Chain;
    use primitives::swap::SwapStatus;
    use std::sync::Arc;

    #[tokio::test]
    async fn test_thorchain_quote_trx_to_bnb() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let provider = Arc::new(NativeProvider::default());
        let swapper = ThorChain::new(provider.clone()).unwrap();

        let from_asset = SwapperQuoteAsset::from(Chain::Tron.as_asset_id());
        let to_asset = SwapperQuoteAsset::from(Chain::SmartChain.as_asset_id());
        let mut request = mock_quote(from_asset, to_asset);
        request.value = BigUint::from(100_000_000u64);

        let quote = swapper.get_quote(&request).await?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        assert!(quote.eta_in_seconds.is_some());
        assert!(!quote.data.routes.is_empty());

        Ok(())
    }

    #[tokio::test]
    async fn test_thorchain_quote_rune_to_bnb() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let provider = Arc::new(NativeProvider::default());
        let swapper = ThorChain::new(provider.clone()).unwrap();

        let from_asset = SwapperQuoteAsset::from(Chain::Thorchain.as_asset_id());
        let to_asset = SwapperQuoteAsset::from(Chain::SmartChain.as_asset_id());
        let mut request = mock_quote(from_asset, to_asset);
        request.value = BigUint::from(1_000_000_000u64);

        let quote = swapper.get_quote(&request).await?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        assert!(quote.eta_in_seconds.is_some());
        assert!(!quote.data.routes.is_empty());

        Ok(())
    }

    #[tokio::test]
    async fn test_thorchain_quote_rejects_below_min_value() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let provider = Arc::new(NativeProvider::default());
        let swapper = ThorChain::new(provider.clone()).unwrap();

        let from_asset = SwapperQuoteAsset::from(Chain::Xrp.as_asset_id());
        let to_asset = SwapperQuoteAsset::from(Chain::Thorchain.as_asset_id());
        let mut request = mock_quote(from_asset, to_asset);
        request.value = BigUint::from(1u64);

        let err = swapper.get_quote(&request).await.expect_err("expected error");
        assert!(matches!(err, SwapperError::InputAmountError { .. }));

        Ok(())
    }

    #[tokio::test]
    async fn test_thorchain_get_swap_result() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let provider = Arc::new(NativeProvider::default());
        let swapper = ThorChain::new(provider.clone()).unwrap();

        let tx_hash = "324c16cf014cceca1b2e1c078417f736c9833197735b71a4e875bbb3b07b2fe4";
        let result = swapper.get_swap_result(&SwapResultRequest::new(Chain::Doge, tx_hash)).await?;

        assert_eq!(result.status, SwapStatus::Completed);

        let metadata = result.metadata.unwrap();
        assert_eq!(metadata.from_asset, Chain::Doge.as_asset_id());
        assert!(metadata.from_value > BigUint::ZERO);
        assert!(metadata.to_value > BigUint::ZERO);
        assert_eq!(metadata.provider.unwrap(), "thorchain");

        Ok(())
    }
}
