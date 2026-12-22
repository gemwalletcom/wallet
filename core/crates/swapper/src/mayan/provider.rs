use super::{
    asset::{asset_id_for_token, supported_assets as mayan_supported_assets, token_id_for_asset},
    cctp_domain::CCTP_TOKEN_DECIMALS,
    client::MayanClient,
    constants::{
        HYPERCORE_USDC_SETTLED_DECIMALS, MAYAN_CPI_PROXY_PROGRAM_ID, MAYAN_DEPOSIT_CONTRACTS, MAYAN_FAST_MCTP_PROGRAM_ID, MAYAN_FEE_MANAGER_PROGRAM_ID, MAYAN_FORWARDER, MAYAN_MAX_SLIPPAGE_BPS, MAYAN_MCTP_PROGRAM_ID,
        MAYAN_PAYLOAD_WRITER_PROGRAM_ID, MAYAN_PROGRAM_ID, MAYAN_SEND_CONTRACTS,
    },
    mapper::map_swap_result,
    model::{MayanChain, MayanQuote, MayanQuoteCommon, MayanTransactionResult, QuoteParams, SwiftVersion},
    tx_builder::{amount::fractional_amount, fast_mctp, mctp, mono_chain, swift},
    wormhole_chain,
};
use crate::amount_to_value;
use crate::client_factory::create_eth_client;
use crate::{
    Binding, Contracts, ProviderType, Quote, QuoteDataInput, QuoteRequest, RpcClient, RpcProvider, SwapAmountMode, SwapResult, SwapResultRequest, Swapper, SwapperChainAsset, SwapperError, SwapperProvider, SwapperQuoteAsset,
    SwapperQuoteData,
    config::get_swap_proxy_url,
    cross_chain::VaultAddresses,
    fees::{default_referral_address, default_referral_fees, subtract_bps},
    route_cache::Cache,
};
use async_trait::async_trait;
use gem_client::Client;
use gem_evm::rpc::client::FUNCTION_ERC20_DECIMALS;
use num_bigint::BigUint;
use primitives::{
    Chain, ChainType, HOUR,
    contract_constants::{EVM_ZERO_ADDRESS, SOLANA_JUPITER_PROGRAM_ID},
    decode_hex,
    known_assets::HYPERCORE_SPOT_USDC,
    swap::SlippageMode,
};
use std::{collections::BTreeSet, fmt::Debug, sync::Arc};

#[derive(Debug)]
pub struct Mayan<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    provider: ProviderType,
    price_client: MayanClient<C>,
    explorer_client: MayanClient<C>,
    rpc_provider: Arc<dyn RpcProvider>,
    sui_package_id_cache: Cache<&'static str, String>,
}

impl Mayan<RpcClient> {
    pub fn new(rpc_provider: Arc<dyn RpcProvider>) -> Self {
        Self::with_clients(
            MayanClient::new(RpcClient::new(get_swap_proxy_url("mayan/price/v3"), rpc_provider.clone())),
            MayanClient::new(RpcClient::new(get_swap_proxy_url("mayan/explorer/v3"), rpc_provider.clone())),
            rpc_provider,
        )
    }
}

impl<C> Mayan<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    async fn output_token_decimals(&self, result: &MayanTransactionResult) -> Option<u32> {
        if result.to_token_address == EVM_ZERO_ADDRESS {
            return None;
        }
        let chain = result.to_token_chain.parse::<u16>().ok().and_then(wormhole_chain::chain_from_id)?;
        if chain.chain_type() != ChainType::Ethereum {
            return None;
        }
        let [decimals] = create_eth_client(self.rpc_provider.clone(), chain).ok()?.batch_eth_call(&result.to_token_address, [FUNCTION_ERC20_DECIMALS]).await.ok()?;
        decode_hex(&decimals).ok()?.last().map(|decimals| u32::from(*decimals))
    }

    pub fn with_clients(price_client: MayanClient<C>, explorer_client: MayanClient<C>, rpc_provider: Arc<dyn RpcProvider>) -> Self {
        Self {
            provider: ProviderType::new(SwapperProvider::Mayan),
            price_client,
            explorer_client,
            rpc_provider,
            sui_package_id_cache: Cache::new(HOUR),
        }
    }

    fn supported_source_chain(chain: Chain) -> bool {
        match chain.chain_type() {
            ChainType::Ethereum | ChainType::Solana | ChainType::Sui => true,
            ChainType::Bitcoin
            | ChainType::Cosmos
            | ChainType::Ton
            | ChainType::Tron
            | ChainType::Aptos
            | ChainType::Xrp
            | ChainType::Near
            | ChainType::Stellar
            | ChainType::Algorand
            | ChainType::Polkadot
            | ChainType::Cardano
            | ChainType::HyperCore => false,
        }
    }

    fn supports_chain_pair(&self, from_chain: Chain, to_chain: Chain) -> bool {
        let supported_assets = mayan_supported_assets();
        Self::supported_source_chain(from_chain) && supported_assets.iter().any(|asset| asset.get_chain() == from_chain) && supported_assets.iter().any(|asset| asset.get_chain() == to_chain)
    }
}

const MINIMUM_ROUNDING_BPS: u32 = 1;

fn settles_in_asset_decimals(asset: &SwapperQuoteAsset, route: &MayanQuoteCommon) -> bool {
    let decimals = if asset.asset_id() == HYPERCORE_SPOT_USDC.id { HYPERCORE_USDC_SETTLED_DECIMALS } else { asset.decimals };
    route.to_token.decimals == decimals
}

fn bridges_minimum_out(route: &MayanQuote) -> Result<bool, SwapperError> {
    let (min_middle_amount, has_auction) = match route {
        MayanQuote::Mctp(route) => (&route.min_middle_amount, route.has_auction),
        MayanQuote::FastMctp(route) => (&route.min_middle_amount, route.has_auction),
        MayanQuote::Swift(_) | MayanQuote::MonoChain(_) => return Ok(true),
    };
    match (has_auction, min_middle_amount) {
        (Some(true), _) | (Some(false) | None, None) => Ok(true),
        (Some(false) | None, Some(min_middle_amount)) => Ok(fractional_amount::<BigUint>(min_middle_amount, CCTP_TOKEN_DECIMALS)? >= fractional_amount::<BigUint>(&route.common().min_amount_out, CCTP_TOKEN_DECIMALS)?),
    }
}

fn validate_route(quote: &Quote, route: &MayanQuote) -> Result<(), SwapperError> {
    let bridges_minimum_out = bridges_minimum_out(route)?;
    let route = route.common();
    let from_asset = quote.request.from_asset.asset_id();
    let to_asset = quote.request.to_asset.asset_id();
    let amount = route.effective_amount_in64.parse::<BigUint>().map_err(|_| SwapperError::InvalidRoute)?;
    let spends_quoted_asset = asset_id_for_token(from_asset.chain, &route.from_token.contract).as_ref() == Some(&from_asset);
    let pays_quoted_asset = route.to_chain == wormhole_chain::name_for_chain(to_asset.chain)? && asset_id_for_token(to_asset.chain, &route.to_token.contract).as_ref() == Some(&to_asset);
    let pays_quoted_minimum = fractional_amount::<BigUint>(&route.min_amount_out, quote.request.to_asset.decimals)? >= subtract_bps(&quote.to_value, quote.data.slippage_bps.saturating_add(MINIMUM_ROUNDING_BPS));
    if !spends_quoted_asset || !pays_quoted_asset || !bridges_minimum_out || !settles_in_asset_decimals(&quote.request.to_asset, route) || !pays_quoted_minimum || amount > quote.from_value {
        return Err(SwapperError::InvalidRoute);
    }
    Ok(())
}

#[async_trait]
impl<C> Swapper for Mayan<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    fn provider(&self) -> &ProviderType {
        &self.provider
    }

    fn supported_assets(&self) -> Vec<SwapperChainAsset> {
        mayan_supported_assets()
    }

    fn amount_mode(&self, _request: &QuoteRequest) -> SwapAmountMode {
        SwapAmountMode::Fixed
    }

    fn binding(&self, quote: &Quote) -> Binding {
        match quote.request.from_asset.chain().chain_type() {
            ChainType::Ethereum => Binding::Contracts(Contracts::new(vec![MAYAN_FORWARDER])),
            ChainType::Solana => Binding::Contracts(Contracts::new(vec![
                MAYAN_CPI_PROXY_PROGRAM_ID,
                MAYAN_PROGRAM_ID,
                MAYAN_MCTP_PROGRAM_ID,
                MAYAN_FAST_MCTP_PROGRAM_ID,
                MAYAN_FEE_MANAGER_PROGRAM_ID,
                MAYAN_PAYLOAD_WRITER_PROGRAM_ID,
                SOLANA_JUPITER_PROGRAM_ID,
            ])),
            ChainType::Sui => Binding::BuiltOnDevice,
            ChainType::Bitcoin
            | ChainType::Cosmos
            | ChainType::Ton
            | ChainType::Tron
            | ChainType::Aptos
            | ChainType::Xrp
            | ChainType::Near
            | ChainType::Stellar
            | ChainType::Algorand
            | ChainType::Polkadot
            | ChainType::Cardano
            | ChainType::HyperCore => Binding::Contracts(Contracts::default()),
        }
    }

    async fn get_quote(&self, request: &QuoteRequest) -> Result<Quote, SwapperError> {
        if !self.supports_chain_pair(request.from_asset.chain(), request.to_asset.chain()) {
            return Err(SwapperError::NotSupportedChain);
        }

        let from_value = request.value.clone();
        let from_asset = request.from_asset.asset_id();
        let to_asset = request.to_asset.asset_id();
        let referral_fees = default_referral_fees();
        let routes = self
            .price_client
            .get_quotes(QuoteParams {
                amount_in64: from_value.to_string(),
                from_token: token_id_for_asset(&from_asset)?,
                from_chain: wormhole_chain::name_for_chain(from_asset.chain)?.to_string(),
                to_token: token_id_for_asset(&to_asset)?,
                to_chain: wormhole_chain::name_for_chain(to_asset.chain)?.to_string(),
                referrer: default_referral_address(Chain::Solana),
                referrer_bps: referral_fees.for_chain(from_asset.chain).map_or(0, |fee| fee.bps),
                slippage_bps: request.options.slippage.bps.min(MAYAN_MAX_SLIPPAGE_BPS),
                slippage_mode: request.options.slippage.mode,
            })
            .await
            .map_err(|error| map_quote_error(error, request.from_asset.decimals))?;
        let route = Self::select_route(&routes, from_asset.chain, to_asset.chain).ok_or(SwapperError::NoQuoteAvailable)?;
        let allowed_slippage_bps = match request.options.slippage.mode {
            SlippageMode::Exact => request.options.slippage.bps,
            SlippageMode::Auto => MAYAN_MAX_SLIPPAGE_BPS,
        };
        if route.common().slippage_bps > allowed_slippage_bps {
            return Err(SwapperError::InvalidRoute);
        }
        let to_value = route.common().expected_output_value(request.to_asset.decimals)?;
        let quote = Quote {
            from_value,
            ..Quote::from_route(request, self.provider(), to_value, route.common().slippage_bps, route, Some(route.common().eta_seconds))?
        };
        validate_route(&quote, route)?;
        Ok(quote)
    }

    async fn get_quote_data(&self, quote: &Quote, _data: QuoteDataInput) -> Result<SwapperQuoteData, SwapperError> {
        let route: MayanQuote = quote.route_data()?;
        validate_route(quote, &route)?;
        match (quote.request.from_asset.chain().chain_type(), &route) {
            (ChainType::Ethereum, MayanQuote::Swift(route)) => swift::evm::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone()).await,
            (ChainType::Ethereum, MayanQuote::Mctp(route)) => mctp::evm::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone()).await,
            (ChainType::Ethereum, MayanQuote::FastMctp(route)) => fast_mctp::evm::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone()).await,
            (ChainType::Ethereum, MayanQuote::MonoChain(route)) => mono_chain::evm::build_quote_data(quote, route, self.rpc_provider.clone()).await,
            (ChainType::Solana, MayanQuote::Swift(route)) => swift::solana::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone()).await,
            (ChainType::Solana, MayanQuote::Mctp(route)) => mctp::solana::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone()).await,
            (ChainType::Solana, MayanQuote::FastMctp(route)) => fast_mctp::solana::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone()).await,
            (ChainType::Sui, MayanQuote::Mctp(route)) => mctp::sui::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone(), &self.sui_package_id_cache).await,
            (ChainType::Sui, MayanQuote::FastMctp(route)) => fast_mctp::sui::build_quote_data(&self.price_client, quote, route, self.rpc_provider.clone(), &self.sui_package_id_cache).await,
            (ChainType::Solana, MayanQuote::MonoChain(_)) | (ChainType::Sui, MayanQuote::Swift(_) | MayanQuote::MonoChain(_)) => Err(SwapperError::InvalidRoute),
            (
                ChainType::Bitcoin
                | ChainType::Cosmos
                | ChainType::Ton
                | ChainType::Tron
                | ChainType::Aptos
                | ChainType::Xrp
                | ChainType::Near
                | ChainType::Stellar
                | ChainType::Algorand
                | ChainType::Polkadot
                | ChainType::Cardano
                | ChainType::HyperCore,
                _,
            ) => Err(SwapperError::NotSupportedChain),
        }
    }

    async fn get_swap_result(&self, request: &SwapResultRequest) -> Result<SwapResult, SwapperError> {
        let result = self.explorer_client.get_transaction_status(&request.transaction_hash).await?;
        let output_decimals = self.output_token_decimals(&result).await;
        Ok(map_swap_result(&result, output_decimals))
    }

    async fn get_vault_addresses(&self) -> Result<VaultAddresses, SwapperError> {
        let api_addresses = MayanChain::unique_addresses(self.price_client.get_chains().await?);
        let deposit: BTreeSet<String> = MAYAN_DEPOSIT_CONTRACTS.iter().map(|contract| contract.contract.to_string()).chain(api_addresses.iter().cloned()).collect();
        let send: BTreeSet<String> = MAYAN_SEND_CONTRACTS.iter().map(|contract| contract.contract.to_string()).chain(api_addresses).collect();

        Ok(VaultAddresses {
            deposit: deposit.into_iter().collect(),
            send: send.into_iter().collect(),
        })
    }
}

impl<C> Mayan<C>
where
    C: Client + Clone + Send + Sync + Debug + 'static,
{
    fn select_route(routes: &[MayanQuote], source_chain: Chain, destination_chain: Chain) -> Option<&MayanQuote> {
        if source_chain == Chain::Hyperliquid && destination_chain == Chain::HyperCore {
            return routes
                .iter()
                .find(|route| route.as_mono_chain().is_some())
                .or_else(|| routes.iter().find(|route| route.as_swift().is_some_and(|swift| swift.swift_version == Some(SwiftVersion::V2))))
                .or_else(|| routes.iter().find(|route| route.as_mctp().is_some()));
        }

        match source_chain.chain_type() {
            ChainType::Sui => routes.iter().find(|route| route.as_fast_mctp().is_some()).or_else(|| routes.iter().find(|route| route.as_mctp().is_some())),
            ChainType::Ethereum => routes
                .iter()
                .find(|route| route.as_swift().is_some_and(|swift| swift.swift_version == Some(SwiftVersion::V2)))
                .or_else(|| routes.iter().find(|route| route.as_mono_chain().is_some()))
                .or_else(|| routes.iter().find(|route| route.as_fast_mctp().is_some()))
                .or_else(|| routes.iter().find(|route| route.as_mctp().is_some())),
            ChainType::Solana => routes
                .iter()
                .find(|route| route.as_swift().is_some_and(|swift| swift.swift_version == Some(SwiftVersion::V2)))
                .or_else(|| routes.iter().find(|route| route.as_fast_mctp().is_some()))
                .or_else(|| routes.iter().find(|route| route.as_mctp().is_some())),
            _ => routes
                .iter()
                .find(|route| route.as_swift().is_some_and(|swift| swift.swift_version == Some(SwiftVersion::V2)))
                .or_else(|| routes.iter().find(|route| route.as_mctp().is_some())),
        }
    }
}

fn map_quote_error(error: SwapperError, decimals: u32) -> SwapperError {
    error.map_min_amount(|min_amount| amount_to_value(min_amount, decimals))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{mayan::model::MayanToken, testkit::mock_quote};
    use primitives::asset_constants::{SOLANA_USDC_ASSET_ID, SUI_USDC_TOKEN_ID};

    #[test]
    fn test_validate_route() {
        let mctp = MayanMctpQuote::mock_solana_to_sui();
        let route = MayanQuote::Mctp(Box::new(mctp.clone()));
        let request = |from: AssetId, to: AssetId| mock_quote(SwapperQuoteAsset::from(from), SwapperQuoteAsset { decimals: 6, ..SwapperQuoteAsset::from(to) });
        let sui_usdc = AssetId::from_token(Chain::Sui, SUI_USDC_TOKEN_ID);
        let quote = Quote::mock_with_request(&request(SOLANA_USDC_ASSET_ID.clone(), sui_usdc.clone()));
        let coin = MayanQuote::Mctp(Box::new(MayanMctpQuote {
            common: MayanQuoteCommon {
                from_token: MayanToken {
                    contract: EVM_ZERO_ADDRESS.to_string(),
                    ..mctp.common.from_token.clone()
                },
                ..mctp.common.clone()
            },
            ..mctp.clone()
        }));

        assert_eq!(validate_route(&quote, &route), Ok(()));
        assert_eq!(
            validate_route(
                &Quote {
                    to_value: BigUint::from(803_620u64),
                    ..quote.clone()
                },
                &route
            ),
            Ok(()),
            "a minimum a unit under the quote's is rounding"
        );
        assert_eq!(validate_route(&Quote::mock_with_request(&request(AssetId::from_chain(Chain::Solana), sui_usdc.clone())), &coin), Ok(()));
        for (quote, reason) in [
            (
                Quote {
                    from_value: BigUint::from(999_999u64),
                    ..quote.clone()
                },
                "a route that spends more than quoted",
            ),
            (Quote::mock_with_request(&request(AssetId::from_chain(Chain::Solana), sui_usdc.clone())), "a route that spends another asset than quoted"),
            (
                Quote::mock_with_request(&request(SOLANA_USDC_ASSET_ID.clone(), AssetId::from_chain(Chain::Sui))),
                "a route that pays out another asset than quoted",
            ),
            (
                Quote::mock_with_request(&request(SOLANA_USDC_ASSET_ID.clone(), AssetId::from_token(Chain::Base, SUI_USDC_TOKEN_ID))),
                "a route that pays out on another network than quoted",
            ),
            (
                Quote {
                    to_value: BigUint::from(810_000u64),
                    ..quote.clone()
                },
                "a route that accepts less than the minimum the quote shows",
            ),
            (
                Quote::mock_with_request(&mock_quote(
                    SwapperQuoteAsset::from(SOLANA_USDC_ASSET_ID.clone()),
                    SwapperQuoteAsset {
                        decimals: 8,
                        ..SwapperQuoteAsset::from(sui_usdc)
                    },
                )),
                "a route that names other decimals for the asset than it has, which would sign a smaller minimum",
            ),
        ] {
            assert_eq!(validate_route(&quote, &route), Err(SwapperError::InvalidRoute), "{reason}");
        }
    }

    #[test]
    fn test_validate_route_bridges_minimum_out() {
        let mctp = MayanMctpQuote::mock_solana_to_sui();
        let quote = Quote::mock_with_request(&mock_quote(
            SwapperQuoteAsset::from(SOLANA_USDC_ASSET_ID.clone()),
            SwapperQuoteAsset {
                decimals: 6,
                ..SwapperQuoteAsset::from(AssetId::from_token(Chain::Sui, SUI_USDC_TOKEN_ID))
            },
        ));
        let route = |min_middle_amount: f64, has_auction: bool| {
            MayanQuote::Mctp(Box::new(MayanMctpQuote {
                min_middle_amount: Some(serde_json::json!(min_middle_amount)),
                has_auction: Some(has_auction),
                ..mctp.clone()
            }))
        };

        assert_eq!(validate_route(&quote, &route(0.7996, false)), Ok(()));
        assert_eq!(validate_route(&quote, &route(0.000001, true)), Ok(()), "an auction signs the minimum out at the destination");
        assert_eq!(
            validate_route(&quote, &route(0.7995, false)),
            Err(SwapperError::InvalidRoute),
            "a bridge without an auction pays out what it bridges, so the bridged minimum must cover the minimum out"
        );
    }

    #[test]
    fn test_binding() {
        let provider = Mayan::with_clients(MayanClient::new(MockClient::new()), MayanClient::new(MockClient::new()), Arc::new(ProviderMock::new("{}".to_string())));

        assert_eq!(
            provider.binding(&Quote::mock_from(&AssetId::from_chain(Chain::Base))),
            Binding::Contracts(Contracts::new(vec![MAYAN_FORWARDER])),
            "every EVM network calls the forwarder"
        );
        assert_eq!(provider.binding(&Quote::mock_from(&AssetId::from_chain(Chain::Sui))), Binding::BuiltOnDevice, "a Sui transaction carries its packages inside");
        assert_eq!(
            provider.binding(&Quote::mock_from(&AssetId::from_chain(Chain::Tron))),
            Binding::Contracts(Contracts::default()),
            "a network Mayan does not swap from is refused"
        );
    }

    #[test]
    fn test_map_quote_error() {
        let error = SwapperError::InputAmountError { min_amount: Some("1,234.5".to_string()) };
        assert_eq!(map_quote_error(error, 6), SwapperError::InputAmountError { min_amount: Some("1234500000".to_string()) });
        assert_eq!(map_quote_error(SwapperError::NoQuoteAvailable, 6), SwapperError::NoQuoteAvailable);
    }
    use crate::mayan::{
        constants::MAYAN_CPI_PROXY_PROGRAM_ID,
        model::{MayanFastMctpQuote, MayanMctpQuote, MayanMonoChainQuote, MayanSwiftQuote},
    };
    use crate::models::Options;
    use crate::{SwapperQuoteAsset, alien::mock::ProviderMock};
    use gem_client::testkit::MockClient;
    use primitives::{
        AssetId, AssetType,
        asset_constants::{ARBITRUM_USDC_ASSET_ID, HYPERCORE_SPOT_USDC_ASSET_ID},
    };

    #[tokio::test]
    async fn test_get_vault_addresses() {
        let price_client = MockClient::new().with_get(|path| {
            assert_eq!(path, "/chains");
            Ok(br#"[
                    {"mayanContractAddress":"0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
                    {"mayanContractAddress":"0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"},
                    {"mayanContractAddress":""},
                    {"mayanContractAddress":"0x0000000000000000000000000000000000000000"}
                ]"#
            .to_vec())
        });
        let provider = Mayan::with_clients(MayanClient::new(price_client), MayanClient::new(MockClient::new()), Arc::new(ProviderMock::new("{}".to_string())));

        let addresses = provider.get_vault_addresses().await.unwrap();
        let api_address = "0xaAaAaAaaAaAaAaaAaAAAAAAAAaaaAaAaAaaAaaAa".to_string();

        assert_eq!(addresses.deposit.iter().filter(|address| *address == &api_address).count(), 1);
        assert_eq!(addresses.send.iter().filter(|address| *address == &api_address).count(), 1);
        assert!(addresses.deposit.iter().any(|address| address == MAYAN_CPI_PROXY_PROGRAM_ID));
        assert!(addresses.send.iter().any(|address| address == "0xD78D199f8C402e7B5Cc2abE278dF0412400a3BAe"));
        assert!(!addresses.deposit.iter().chain(&addresses.send).any(|address| address == EVM_ZERO_ADDRESS));
    }

    #[tokio::test]
    async fn test_get_quote_rescales_mayan_base_units_to_destination_asset_decimals() {
        let price_client = MockClient::new().with_get(|path| {
            assert!(path.starts_with("/quote?"));
            Ok(include_bytes!("test/quote_response_swift_hypercore.json").to_vec())
        });
        let provider = Mayan::with_clients(MayanClient::new(price_client), MayanClient::new(MockClient::new()), Arc::new(ProviderMock::new("{}".to_string())));
        let request = QuoteRequest {
            value: BigUint::from(7000000u64),
            options: Options::new_with_slippage(5.into()),
            ..mock_quote(
                SwapperQuoteAsset {
                    id: ARBITRUM_USDC_ASSET_ID.to_string(),
                    symbol: "USDC".to_string(),
                    decimals: 6,
                    asset_type: AssetType::ERC20,
                },
                SwapperQuoteAsset {
                    id: HYPERCORE_SPOT_USDC_ASSET_ID.to_string(),
                    symbol: "USDC".to_string(),
                    decimals: 8,
                    asset_type: AssetType::SPOT,
                },
            )
        };

        let quote = provider.get_quote(&request).await.unwrap();

        assert_eq!(quote.to_value, BigUint::from(602333700u64));
        let tighter = QuoteRequest {
            options: Options::new_with_slippage(4.into()),
            ..request
        };
        assert_eq!(provider.get_quote(&tighter).await.unwrap_err(), SwapperError::InvalidRoute, "a route with more slippage than the wallet set");

        let replying = |edit: fn(&mut serde_json::Value)| {
            let mut reply: serde_json::Value = serde_json::from_slice(include_bytes!("test/quote_response_swift_hypercore.json")).unwrap();
            edit(&mut reply["quotes"][0]);
            let price_client = MockClient::new().with_get(move |_| Ok(serde_json::to_vec(&reply).unwrap()));
            Mayan::with_clients(MayanClient::new(price_client), MayanClient::new(MockClient::new()), Arc::new(ProviderMock::new("{}".to_string())))
        };
        let auto = QuoteRequest { options: Options::default(), ..tighter };
        assert!(replying(|_| {}).get_quote(&auto).await.is_ok());
        assert_eq!(
            replying(|quote| quote["slippageBps"] = serde_json::json!(MAYAN_MAX_SLIPPAGE_BPS + 1)).get_quote(&auto).await.unwrap_err(),
            SwapperError::InvalidRoute,
            "an Auto slippage above the most Mayan is asked for"
        );
        assert_eq!(
            replying(|quote| quote["toToken"]["decimals"] = serde_json::json!(2)).get_quote(&auto).await.unwrap_err(),
            SwapperError::InvalidRoute,
            "a reply that names fewer decimals than HyperCore USDC settles in"
        );
        assert_eq!(
            replying(|quote| quote["minAmountOut"] = serde_json::json!(5)).get_quote(&auto).await.unwrap_err(),
            SwapperError::InvalidRoute,
            "a route that accepts less than the minimum the quote would show is left out of the list"
        );
    }

    #[tokio::test]
    async fn test_get_quote_rejects_hypercore_native_asset_before_quote_request() {
        let price_client = MockClient::new().with_get(|_| panic!("unsupported asset should not call Mayan"));
        let provider = Mayan::with_clients(MayanClient::new(price_client), MayanClient::new(MockClient::new()), Arc::new(ProviderMock::new("{}".to_string())));
        let request = QuoteRequest {
            value: BigUint::from(30000000000000000u64),
            options: Options::default(),
            ..mock_quote(SwapperQuoteAsset::from(AssetId::from_chain(Chain::Ethereum)), SwapperQuoteAsset::from(AssetId::from_chain(Chain::HyperCore)))
        };

        assert_eq!(provider.get_quote(&request).await.unwrap_err(), SwapperError::NotSupportedAsset);
    }

    #[test]
    fn test_select_route_falls_back_to_mctp_for_non_sui_source() {
        let routes = vec![MayanQuote::Mctp(Box::new(MayanMctpQuote::mock()))];

        assert!(Mayan::<MockClient>::select_route(&routes, Chain::Ethereum, Chain::Sui).unwrap().as_mctp().is_some());
        assert!(Mayan::<MockClient>::select_route(&routes, Chain::Solana, Chain::Sui).unwrap().as_mctp().is_some());
    }

    #[test]
    fn test_select_route_prefers_fast_mctp_before_mctp_when_supported() {
        let routes = vec![MayanQuote::Mctp(Box::new(MayanMctpQuote::mock())), MayanQuote::FastMctp(Box::new(MayanFastMctpQuote::mock()))];

        assert!(Mayan::<MockClient>::select_route(&routes, Chain::Ethereum, Chain::Base).unwrap().as_fast_mctp().is_some());
        assert!(Mayan::<MockClient>::select_route(&routes, Chain::Solana, Chain::Base).unwrap().as_fast_mctp().is_some());
        assert!(Mayan::<MockClient>::select_route(&routes, Chain::Solana, Chain::Sui).unwrap().as_fast_mctp().is_some());
        assert!(Mayan::<MockClient>::select_route(&routes, Chain::Sui, Chain::Base).unwrap().as_fast_mctp().is_some());
        assert!(Mayan::<MockClient>::select_route(&routes[..1], Chain::Sui, Chain::Base).unwrap().as_mctp().is_some());
    }

    #[test]
    fn test_select_route_prefers_mono_chain_for_hyperevm_to_hypercore() {
        let routes = vec![
            MayanQuote::Swift(Box::new(MayanSwiftQuote::mock())),
            MayanQuote::Mctp(Box::new(MayanMctpQuote::mock())),
            MayanQuote::MonoChain(Box::new(MayanMonoChainQuote::mock())),
        ];

        assert!(Mayan::<MockClient>::select_route(&routes, Chain::Hyperliquid, Chain::HyperCore).unwrap().as_mono_chain().is_some());
    }

    #[test]
    fn test_supports_chain_pair_allows_hyperevm_to_hypercore_only() {
        let provider = Mayan::with_clients(MayanClient::new(MockClient::new()), MayanClient::new(MockClient::new()), Arc::new(ProviderMock::new("{}".to_string())));

        assert!(provider.supports_chain_pair(Chain::Hyperliquid, Chain::HyperCore));
        assert!(!provider.supports_chain_pair(Chain::HyperCore, Chain::Hyperliquid));
    }
}

#[cfg(all(test, feature = "swap_integration_tests"))]
mod swap_integration_tests {
    use super::*;
    use crate::testkit::{TEST_SUI_WALLET, mock_quote};
    use crate::{QuoteDataInput, SwapperQuoteAsset, mayan::constants::MAYAN_FORWARDER, models::Options};
    use gem_reqwest::NativeProvider;
    use num_bigint::BigUint;
    use primitives::{
        Asset, AssetId,
        asset_constants::{HYPEREVM_USDC_ASSET_ID, POLYGON_USDT_ASSET_ID, SOLANA_USDC_ASSET_ID, SUI_USDC_ASSET_ID, SUI_WAL_ASSET_ID},
        known_assets::BASE_USDC,
        swap::{Slippage, SlippageMode, SwapStatus},
    };
    use std::{future::Future, time::Instant};

    async fn timed<T, E>(label: &str, future: impl Future<Output = Result<T, E>>) -> Result<T, E> {
        let started_at = Instant::now();
        let result = future.await;
        println!("{label}: {:?}", started_at.elapsed());
        result
    }

    #[tokio::test]
    async fn test_mayan_provider_get_swift_evm_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Ethereum)),
            to_asset: SwapperQuoteAsset::from(&Asset::from_chain(Chain::Solana)),
            wallet_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            destination_address: "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy".to_string(),
            value: BigUint::from(50000000000000000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan swift evm quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan swift evm quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        assert_eq!(quote.data.provider, provider.provider().clone());
        assert_eq!(quote.data.routes.len(), 1);
        let MayanQuote::Swift(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_eq!(route.from_chain, wormhole_chain::WormholeChain::Ethereum.as_ref());
        assert_eq!(route.to_chain, wormhole_chain::WormholeChain::Solana.as_ref());
        assert!(!quote_data.to.is_empty());
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_swift_solana_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(SOLANA_USDC_ASSET_ID.clone()),
            to_asset: SwapperQuoteAsset::from(&*BASE_USDC),
            wallet_address: "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy".to_string(),
            destination_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            value: BigUint::from(5000000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan swift solana quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan swift solana quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        assert_eq!(quote.data.provider, provider.provider().clone());
        assert_eq!(quote.data.routes.len(), 1);
        let MayanQuote::Swift(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_eq!(route.from_chain, wormhole_chain::WormholeChain::Solana.as_ref());
        assert_eq!(route.to_chain, wormhole_chain::WormholeChain::Base.as_ref());
        assert!(quote_data.to.is_empty());
        assert_eq!(quote_data.value, BigUint::from(0u64));
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_swift_solana_swap_first_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Solana)),
            to_asset: SwapperQuoteAsset::from(&*BASE_USDC),
            wallet_address: "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy".to_string(),
            destination_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            value: BigUint::from(100_000_000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan swift solana swap-first quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan swift solana swap-first quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        let MayanQuote::Swift(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_ne!(route.swift_input_contract.as_deref(), Some(route.from_token.contract.as_str()), "the route swaps SOL on Solana before the bridge");
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_fast_mctp_sui_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Sui)),
            to_asset: SwapperQuoteAsset::from(&*BASE_USDC),
            wallet_address: "0xa9bd0493f9bd1f792a4aedc1f99d54535a75a46c38fd56a8f2c6b7c8d75817a1".to_string(),
            destination_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            value: BigUint::from(1000000000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan fast mctp sui quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan fast mctp sui quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        assert_eq!(quote.data.provider, provider.provider().clone());
        assert_eq!(quote.data.routes.len(), 1);
        let MayanQuote::FastMctp(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_eq!(route.from_chain, wormhole_chain::WormholeChain::Sui.as_ref());
        assert_eq!(route.to_chain, wormhole_chain::WormholeChain::Base.as_ref());
        assert!(quote_data.to.is_empty());
        assert_eq!(quote_data.value, BigUint::from(0u64));
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_sui_token_quote_and_data() -> Result<(), SwapperError> {
        let provider = Mayan::new(Arc::new(NativeProvider::default().set_debug(false)));
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(SUI_WAL_ASSET_ID.clone()),
            to_asset: SwapperQuoteAsset::from(&*BASE_USDC),
            wallet_address: TEST_SUI_WALLET.to_string(),
            destination_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            value: BigUint::from(5_000_000_000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan sui token quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan sui token quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        assert!(quote.to_value > BigUint::ZERO);
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_fast_mctp_solana_to_sui_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(SOLANA_USDC_ASSET_ID.clone()),
            to_asset: SwapperQuoteAsset {
                decimals: 6,
                ..SwapperQuoteAsset::from(SUI_USDC_ASSET_ID.clone())
            },
            wallet_address: "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy".to_string(),
            destination_address: "0xa9bd0493f9bd1f792a4aedc1f99d54535a75a46c38fd56a8f2c6b7c8d75817a1".to_string(),
            value: BigUint::from(1000000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan fast mctp solana to sui quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan fast mctp solana to sui quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        let MayanQuote::FastMctp(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_eq!(route.from_chain, wormhole_chain::WormholeChain::Solana.as_ref());
        assert_eq!(route.to_chain, wormhole_chain::WormholeChain::Sui.as_ref());
        assert!(quote_data.to.is_empty());
        assert_eq!(quote_data.value, BigUint::from(0u64));
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_fast_mctp_evm_to_sui_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Ethereum)),
            to_asset: SwapperQuoteAsset {
                decimals: 6,
                ..SwapperQuoteAsset::from(SUI_USDC_ASSET_ID.clone())
            },
            wallet_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            destination_address: "0xa9bd0493f9bd1f792a4aedc1f99d54535a75a46c38fd56a8f2c6b7c8d75817a1".to_string(),
            value: BigUint::from(100000000000000000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan fast mctp evm to sui quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan fast mctp evm to sui quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        let MayanQuote::FastMctp(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_eq!(route.from_chain, wormhole_chain::WormholeChain::Ethereum.as_ref());
        assert_eq!(route.to_chain, wormhole_chain::WormholeChain::Sui.as_ref());
        assert_eq!(quote_data.to, MAYAN_FORWARDER);
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_fast_mctp_sui_usdc_order_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(SUI_USDC_ASSET_ID.clone()),
            to_asset: SwapperQuoteAsset::from(&Asset::from_chain(Chain::Base)),
            wallet_address: "0xa9bd0493f9bd1f792a4aedc1f99d54535a75a46c38fd56a8f2c6b7c8d75817a1".to_string(),
            destination_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            value: BigUint::from(3000000u64),
            options: Options::new_with_slippage(200.into()),
        };

        let quote = timed("mayan fast mctp sui usdc order quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan fast mctp sui usdc order quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        let MayanQuote::FastMctp(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_eq!(route.from_chain, wormhole_chain::WormholeChain::Sui.as_ref());
        assert_eq!(route.has_auction, Some(true));
        assert!(quote.to_value > BigUint::ZERO);
        assert!(quote_data.to.is_empty());
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_provider_get_mono_chain_hyperevm_to_hypercore_quote_and_data() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            options: Options::new_with_slippage(200.into()),
            ..mock_quote(SwapperQuoteAsset::from(HYPEREVM_USDC_ASSET_ID.clone()), SwapperQuoteAsset::from(&*HYPERCORE_SPOT_USDC))
        };

        let quote = timed("mayan mono-chain hyperevm to hypercore quote", provider.get_quote(&request)).await?;
        let quote_data = timed("mayan mono-chain hyperevm to hypercore quote data", provider.get_quote_data(&quote, QuoteDataInput::None)).await?;
        (&provider as &dyn Swapper).verify_binding(&quote, &quote_data)?;

        assert_eq!(quote.from_value, request.value);
        assert!(quote.to_value > BigUint::ZERO);
        let MayanQuote::MonoChain(route) = quote.route_data()? else {
            return Err(SwapperError::InvalidRoute);
        };
        assert_eq!(route.from_chain, wormhole_chain::WormholeChain::Hyperevm.as_ref());
        assert_eq!(route.to_chain, wormhole_chain::WormholeChain::Hypercore.as_ref());
        assert_eq!(quote_data.to, MAYAN_FORWARDER);
        assert!(!quote_data.data.is_empty());
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_exact_slippage_is_applied() -> Result<(), SwapperError> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let request = QuoteRequest {
            from_asset: SwapperQuoteAsset::from(AssetId::from_chain(Chain::Ethereum)),
            to_asset: SwapperQuoteAsset::from(&Asset::from_chain(Chain::Solana)),
            wallet_address: "0x514BCb1F9AAbb904e6106Bd1052B66d2706dBbb7".to_string(),
            destination_address: "7g2rVN8fAAQdPh1mkajpvELqYa3gWvFXJsBLnKfEQfqy".to_string(),
            value: BigUint::from(50000000000000000u64),
            options: Options::new_with_slippage(Slippage { bps: 250, mode: SlippageMode::Exact }),
        };

        let quote = timed("mayan exact slippage quote", provider.get_quote(&request)).await?;

        assert_eq!(quote.data.slippage_bps, 250);
        Ok(())
    }

    #[tokio::test]
    async fn test_mayan_get_swap_result() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let rpc_provider = Arc::new(NativeProvider::default().set_debug(false));
        let provider = Mayan::new(rpc_provider);
        let hash = "0xfb2464f06d38f39a274b2a5e3414dbed43ad405a06295aaeaded8865efc7d4f4";
        let result = provider.get_swap_result(&SwapResultRequest::new(Chain::Ethereum, hash)).await?;

        assert_eq!(result.status, SwapStatus::Completed);
        let metadata = result.metadata.unwrap();
        assert_eq!(metadata.from_asset, POLYGON_USDT_ASSET_ID.clone());
        assert_eq!(metadata.from_value, BigUint::from(35243141u64));
        assert_eq!(metadata.to_asset, AssetId::from_token(Chain::Base, "0xEF5997c2cf2f6c138196f8A6203afc335206b3c1"));
        assert_eq!(metadata.to_value, BigUint::parse_bytes(b"398724622644505839482", 10).unwrap());
        assert_eq!(metadata.provider, Some("mayan".to_string()));
        Ok(())
    }
}
