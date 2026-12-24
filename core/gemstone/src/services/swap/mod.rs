pub mod model;
pub mod quote;
pub mod rules;
pub mod session;
pub mod slippage;
pub mod store;
#[cfg(test)]
pub(crate) mod testkit;

use crate::models::custom_types::GemBigInt;
use futures::FutureExt;
use futures::future::{Either, select};
use primitives::unix_seconds;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::time::Duration;

use primitives::swap::Permit2ApprovalData;
use primitives::{AddressStatus, Asset, Wallet};
use swapper::permit2_data::{Permit2Data, PermitSingle, permit2_data_to_eip712_json};
use swapper::{AssetList, Quote, QuoteDataInput, QuoteRequest, SwapperError, SwapperProvider};

use crate::config::swap_config::get_swap_config;
use crate::gem_swapper::GemSwapper;
use crate::message::sign_type::SignMessage;
use crate::services::assets::GemAssetAction;
use crate::services::clock::sleep;
use crate::services::error::GemServiceError;
use crate::services::transfer::GemTransferData;
use crate::services::wallet_preferences::GemWalletPreferencesService;
use gem_wallet_connect::SignDigestType;
pub use model::{GemAssetRate, GemSwapButtonAction, GemSwapButtonInput, GemSwapPair, GemSwapPairSuggestion, GemSwapQuoteSummary, GemSwapRequote, swap_quote_summary};
use primitives::AssetId;
use session::GemSwapQuoteInput;
pub use session::{GemSwapProviderAnswer, GemSwapQuotePhase, GemSwapQuoteProviders, GemSwapQuotesResult, GemSwapRequest, GemSwapSession, GemSwapTransferPhase};
pub use store::GemSwapStore;

#[derive(uniffi::Object)]
pub struct GemSwapService {
    swapper: Arc<GemSwapper>,
    store: Arc<dyn GemSwapStore>,
    wallet_preferences: Arc<GemWalletPreferencesService>,
}

#[uniffi::export]
impl GemSwapService {
    #[uniffi::constructor]
    pub fn new(swapper: Arc<GemSwapper>, store: Arc<dyn GemSwapStore>, wallet_preferences: Arc<GemWalletPreferencesService>) -> Self {
        Self { swapper, store, wallet_preferences }
    }
}

impl GemSwapService {
    pub fn quote_providers(&self, wallet: &Wallet, from_asset: &Asset, to_asset: &Asset, input: &GemSwapQuoteInput) -> Result<GemSwapQuoteProviders, SwapperError> {
        let request = rules::quote_request(wallet, from_asset, to_asset, input.request.value.clone(), input.use_max_amount, input.request.slippage_bps)?;
        let is_smart_account = self.wallet_preferences.has_account_status(wallet.id.clone(), from_asset.chain(), AddressStatus::SmartAccount7702);
        let providers = self
            .swapper
            .get_providers(&request)?
            .into_iter()
            .filter(|provider| !is_smart_account || !self.swapper.signs_permit2(provider, &request))
            .collect::<Vec<_>>();
        if providers.is_empty() {
            return Err(SwapperError::NoQuoteAvailable);
        }
        Ok(GemSwapQuoteProviders { providers, request })
    }

    pub async fn quote(&self, request: &QuoteRequest, provider: SwapperProvider) -> GemSwapProviderAnswer {
        let close_ms = get_swap_config().quote_round.timing(request.from_asset.chain(), request.to_asset.chain()).close_ms;
        self.quote_within(request, provider, Duration::from_millis(close_ms)).await
    }

    pub async fn suggest_pair(&self, wallet: Wallet, pay_asset_id: Option<AssetId>, receive_asset_id: Option<AssetId>) -> Result<Option<GemSwapPairSuggestion>, GemServiceError> {
        let pay_asset_id = match pay_asset_id {
            Some(asset_id) => Some(asset_id),
            None => self.suggest_pay_asset(&wallet, receive_asset_id.as_ref()).await?,
        };
        let Some(pay_asset_id) = pay_asset_id else { return Ok(None) };
        let receive_asset_id = match receive_asset_id {
            Some(asset_id) => Some(asset_id),
            None => self.suggest_receive_asset(&wallet, &pay_asset_id).await?,
        };
        Ok(Some(GemSwapPairSuggestion { pay_asset_id, receive_asset_id }))
    }

    pub async fn build_transfer(&self, wallet: &Wallet, quote: &Quote, assets: (Asset, Asset), data: QuoteDataInput) -> Result<GemTransferData, SwapperError> {
        let data = self.swapper.get_quote_data(quote, data).await?;
        rules::swap_transfer(wallet, quote, data, assets)
    }

    pub fn leaves_no_dust(&self, wallet: &Wallet, transfer: &GemTransferData) -> bool {
        rules::requote_request(wallet, transfer, &transfer.value).is_ok_and(|(provider, request)| self.swapper.leaves_no_dust(&provider, &request))
    }

    pub async fn requote(&self, wallet: &Wallet, transfer: &GemTransferData) -> Result<GemSwapRequote, SwapperError> {
        self.requote_at(wallet, transfer, &transfer.value).await
    }

    pub async fn requote_at(&self, wallet: &Wallet, transfer: &GemTransferData, value: &GemBigInt) -> Result<GemSwapRequote, SwapperError> {
        let (provider, request) = rules::requote_request(wallet, transfer, value)?;
        let quote = self.swapper.get_quote_by_provider(&provider, &request).await?;
        let transfer = self.build_transfer(wallet, &quote, rules::swap_assets(transfer)?, QuoteDataInput::None).await?;
        Ok(GemSwapRequote { quote, transfer })
    }

    pub async fn transfer_with_permit<E: From<SwapperError>>(
        &self,
        wallet: &Wallet,
        quote: &Quote,
        transfer: &GemTransferData,
        approval: &Permit2ApprovalData,
        sign: impl FnOnce(SignMessage) -> Result<Vec<u8>, E>,
    ) -> Result<GemTransferData, E> {
        let (permit_single, message) = self.permit2_message(quote, approval)?;
        let signature = sign(message)?;
        Ok(self.build_transfer(wallet, quote, rules::swap_assets(transfer)?, QuoteDataInput::Permit2(Permit2Data { permit_single, signature })).await?)
    }

    pub fn pair_for_asset(&self, asset_id: AssetId, has_balance: bool) -> GemSwapPairSuggestion {
        rules::pair_for_asset(asset_id, has_balance)
    }

    pub fn supported_assets(&self, asset_id: AssetId) -> AssetList {
        self.swapper.supported_chains_for_from_asset(&asset_id)
    }
}

impl GemSwapService {
    async fn quote_within(&self, request: &QuoteRequest, provider: SwapperProvider, timeout: Duration) -> GemSwapProviderAnswer {
        let quote = AssertUnwindSafe(self.swapper.get_provider_quote(&provider, request)).catch_unwind();
        let timeout = sleep(timeout);
        futures::pin_mut!(quote, timeout);
        let result = match select(quote, timeout).await {
            Either::Left((Ok(result), _)) => result,
            Either::Left((Err(_), _)) | Either::Right(_) => Err(SwapperError::NoQuoteAvailable),
        };
        match result {
            Ok(quote) => GemSwapProviderAnswer::Quote {
                provider,
                leaves_no_dust: self.swapper.leaves_no_dust(&quote.data.provider.id, &quote.request),
                quote,
            },
            Err(error) => GemSwapProviderAnswer::Failed { provider, error },
        }
    }

    fn permit2_message(&self, quote: &Quote, approval: &Permit2ApprovalData) -> Result<(PermitSingle, SignMessage), SwapperError> {
        let chain = quote.request.from_asset.chain();
        let now = unix_seconds().map_err(|error| SwapperError::TransactionError(error.to_string()))?;
        let permit_single = rules::permit_single(approval, now, &get_swap_config());
        let json = permit2_data_to_eip712_json(chain, permit_single.clone(), &approval.permit2_contract)?;
        let message = SignMessage {
            chain,
            sign_type: SignDigestType::Eip712,
            data: json.into_bytes(),
        };
        Ok((permit_single, message))
    }

    async fn suggest_pay_asset(&self, wallet: &Wallet, receive_asset_id: Option<&AssetId>) -> Result<Option<AssetId>, GemServiceError> {
        let Some(receive_asset_id) = receive_asset_id else {
            return Ok(self.store.get_asset_ids(wallet.id.clone(), rules::pay_candidate_filters(), rules::CANDIDATES_LIMIT).await?.into_iter().next());
        };
        let candidates = self.store.get_asset_ids(wallet.id.clone(), GemAssetAction::SwapPay.filters(), rules::CANDIDATES_LIMIT).await?;
        Ok(rules::spendable_pay_asset(&candidates, receive_asset_id, |asset_id| self.supported_assets(asset_id.clone())))
    }

    async fn suggest_receive_asset(&self, wallet: &Wallet, pay_asset_id: &AssetId) -> Result<Option<AssetId>, GemServiceError> {
        let supported = rules::assets_in_wallet(self.supported_assets(pay_asset_id.clone()), wallet);
        let pairs = self.store.get_swap_pairs(wallet.id.clone()).await?;
        if let Some(asset_id) = rules::most_swapped_receive_asset(&pairs, pay_asset_id, &supported) {
            return Ok(Some(asset_id));
        }
        let action = GemAssetAction::SwapReceive;
        let recents = self.store.get_recent_asset_ids(wallet.id.clone(), action.recent_activity_types(), action.filters(), rules::RECENTS_LIMIT).await?;
        if let Some(asset_id) = rules::first_supported_receive_asset(recents, pay_asset_id, &supported) {
            return Ok(Some(asset_id));
        }
        let candidates = self.store.get_asset_ids(wallet.id.clone(), rules::receive_candidate_filters(supported.clone()), rules::CANDIDATES_LIMIT).await?;
        Ok(rules::first_supported_receive_asset(candidates, pay_asset_id, &supported))
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Chain, asset_constants::SMARTCHAIN_USDT_TOKEN_ID};

    use super::testkit::{MemorySwapStore, SilentSwapper};
    use super::*;
    use crate::services::assets::GemAssetFilter;
    use futures::executor::block_on;
    use primitives::AccountStatuses;
    use swapper::testkit::{MockSwapper, mock_quote};

    #[test]
    fn test_a_smart_account_is_not_offered_a_permit2_provider() {
        let mock = |provider| MockSwapper::new(provider, |request| Ok(Quote::mock_with_request(request)));
        let permit2 = || Box::new(mock(SwapperProvider::UniswapV3).with_pending_permit(Permit2ApprovalData::mock()));
        let wallet = Wallet::mock_with_chains(&[Chain::Ethereum]);
        let (from_asset, to_asset) = (Asset::mock_ethereum_usdc(), Asset::from_chain(Chain::Ethereum));
        let input = GemSwapQuoteInput {
            use_max_amount: false,
            request: GemSwapRequest::mock(),
        };
        let providers = |service: &GemSwapService| service.quote_providers(&wallet, &from_asset, &to_asset, &input).map(|quotes| quotes.providers);
        let service = GemSwapService::mock_with_swappers(vec![permit2(), Box::new(mock(SwapperProvider::Okx))]);
        let permit2_only = GemSwapService::mock_with_swappers(vec![permit2()]);

        assert_eq!(providers(&service).unwrap(), vec![SwapperProvider::UniswapV3, SwapperProvider::Okx]);

        for service in [&service, &permit2_only] {
            let accounts = [AccountStatuses::mock(Chain::Ethereum, vec![AddressStatus::SmartAccount7702])];
            service.wallet_preferences.set_account_statuses(wallet.id.clone(), &accounts).unwrap();
        }

        assert_eq!(providers(&service).unwrap(), vec![SwapperProvider::Okx]);
        assert_eq!(providers(&permit2_only), Err(SwapperError::NoQuoteAvailable));
    }

    #[test]
    fn test_a_provider_silent_past_the_timeout_or_failing_hard_is_left_out() {
        block_on(async {
            let service = GemSwapService::mock_with_swappers(vec![
                Box::new(SilentSwapper::new(SwapperProvider::NearIntents)),
                Box::new(MockSwapper::new(SwapperProvider::Relay, |_| panic!("provider failed"))),
                Box::new(MockSwapper::new(SwapperProvider::UniswapV3, |request| Ok(Quote::mock_with_request(request)))),
            ]);
            let request = mock_quote(AssetId::from_chain(Chain::Ethereum).into(), primitives::asset_constants::ETHEREUM_USDC_ASSET_ID.clone().into());

            assert_eq!(
                service.quote_within(&request, SwapperProvider::NearIntents, Duration::from_millis(10)).await,
                GemSwapProviderAnswer::Failed {
                    provider: SwapperProvider::NearIntents,
                    error: SwapperError::NoQuoteAvailable
                }
            );
            assert_eq!(
                service.quote_within(&request, SwapperProvider::Relay, Duration::from_secs(1)).await,
                GemSwapProviderAnswer::Failed {
                    provider: SwapperProvider::Relay,
                    error: SwapperError::NoQuoteAvailable
                },
                "a provider that panics is a failed answer, not a crash in the app"
            );
            let answer = service.quote_within(&request, SwapperProvider::UniswapV3, Duration::from_millis(10)).await;
            assert!(answer.quote().is_some(), "a provider that answers in time keeps its quote: {answer:?}");
        });
    }

    #[test]
    fn test_a_wallet_that_has_never_paid_with_anything_gets_no_suggestion() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Solana]);

            assert_eq!(GemSwapService::mock(store).suggest_pair(wallet, None, None).await.unwrap(), None);
        });
    }

    #[test]
    fn test_the_pay_asset_comes_from_the_store_only_when_the_caller_names_none() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            *store.asset_ids.lock().unwrap() = vec![Chain::Solana.as_asset_id()];
            let service = GemSwapService::mock(store);
            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Solana]);

            let stored = service.suggest_pair(wallet.clone(), None, None).await.unwrap().unwrap();
            let named = service.suggest_pair(wallet, Some(Chain::Ethereum.as_asset_id()), None).await.unwrap().unwrap();

            assert_eq!(stored.pay_asset_id, Chain::Solana.as_asset_id());
            assert_eq!(named.pay_asset_id, Chain::Ethereum.as_asset_id());
        });
    }

    #[test]
    fn test_a_named_receive_asset_is_kept_and_the_pay_side_is_one_the_wallet_can_spend() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            let tron = Chain::Tron.as_asset_id();
            *store.asset_ids.lock().unwrap() = vec![tron.clone(), Chain::Ethereum.as_asset_id()];
            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Tron]);

            let pair = GemSwapService::mock(store).suggest_pair(wallet, None, Some(tron.clone())).await.unwrap().unwrap();

            assert_eq!(pair.pay_asset_id, Chain::Ethereum.as_asset_id());
            assert_eq!(pair.receive_asset_id, Some(tron));
        });
    }

    #[test]
    fn test_every_candidate_list_is_read_one_page_at_a_time() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            *store.asset_ids.lock().unwrap() = vec![Chain::Solana.as_asset_id()];
            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Solana]);

            let _ = GemSwapService::mock(store.clone()).suggest_pair(wallet, None, None).await.unwrap();

            let limits = store.limits.lock().unwrap().clone();
            assert!(!limits.is_empty(), "a suggestion reads the store");
            assert!(limits.iter().all(|limit| *limit > 0), "a wallet is never read whole: {limits:?}");
            assert!(limits.contains(&rules::CANDIDATES_LIMIT));
            assert!(limits.contains(&rules::RECENTS_LIMIT));
        });
    }

    #[test]
    fn test_a_past_swap_pair_outranks_a_recent_asset() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            *store.pairs.lock().unwrap() = vec![GemSwapPair::mock(Chain::Ethereum, Chain::Solana)];
            *store.recent_asset_ids.lock().unwrap() = vec![Chain::Bitcoin.as_asset_id()];

            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Solana]);
            let suggestion = GemSwapService::mock(store).suggest_pair(wallet, Some(Chain::Ethereum.as_asset_id()), None).await.unwrap().unwrap();

            assert_eq!(suggestion.receive_asset_id, Some(Chain::Solana.as_asset_id()));
        });
    }

    #[test]
    fn test_a_recent_asset_is_used_when_no_pair_was_ever_swapped() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            *store.recent_asset_ids.lock().unwrap() = vec![Chain::Ethereum.as_asset_id(), Chain::Bitcoin.as_asset_id(), Chain::Solana.as_asset_id()];

            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Solana]);
            let suggestion = GemSwapService::mock(store).suggest_pair(wallet, Some(Chain::Ethereum.as_asset_id()), None).await.unwrap().unwrap();

            assert_eq!(
                suggestion.receive_asset_id,
                Some(Chain::Solana.as_asset_id()),
                "the pay asset is never its own receive asset, and neither is a chain the wallet has no account on"
            );
        });
    }

    #[test]
    fn test_a_single_chain_wallet_is_never_suggested_an_asset_it_cannot_receive() {
        block_on(async {
            let usdt_smartchain = AssetId::from_token(Chain::SmartChain, SMARTCHAIN_USDT_TOKEN_ID);
            let store = Arc::new(MemorySwapStore::default());
            *store.pairs.lock().unwrap() = vec![GemSwapPair {
                from_asset_id: Chain::Bitcoin.as_asset_id(),
                to_asset_id: usdt_smartchain.clone(),
            }];
            *store.recent_asset_ids.lock().unwrap() = vec![usdt_smartchain.clone()];
            *store.asset_ids.lock().unwrap() = vec![usdt_smartchain];

            let wallet = Wallet::mock_with_chains(&[Chain::Bitcoin]);
            let suggestion = GemSwapService::mock(store).suggest_pair(wallet, Some(Chain::Bitcoin.as_asset_id()), None).await.unwrap().unwrap();

            assert_eq!(suggestion.pay_asset_id, Chain::Bitcoin.as_asset_id());
            assert_eq!(suggestion.receive_asset_id, None);
        });
    }

    #[test]
    fn test_the_last_resort_only_asks_for_chains_the_wallet_has_an_account_on() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            *store.asset_ids.lock().unwrap() = vec![Chain::Solana.as_asset_id()];
            let store_ref = store.clone();

            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Solana]);
            let suggestion = GemSwapService::mock(store).suggest_pair(wallet, Some(Chain::Ethereum.as_asset_id()), None).await.unwrap().unwrap();

            assert_eq!(suggestion.receive_asset_id, Some(Chain::Solana.as_asset_id()));
            let filters = store_ref.asset_requests.lock().unwrap().first().cloned().unwrap();
            let Some(GemAssetFilter::ChainsOrAssetIds { chains, asset_ids }) = filters.last().cloned() else {
                panic!("the receive candidates are scoped to the supported assets: {filters:?}");
            };
            assert!(chains.iter().all(|chain| [Chain::Ethereum, Chain::Solana].contains(chain)), "{chains:?}");
            assert!(asset_ids.iter().all(|asset_id| [Chain::Ethereum, Chain::Solana].contains(&asset_id.chain)), "{asset_ids:?}");
        });
    }

    #[test]
    fn test_every_candidate_list_is_asked_with_the_swap_asset_rules() {
        block_on(async {
            let store = Arc::new(MemorySwapStore::default());
            *store.asset_ids.lock().unwrap() = vec![Chain::Ethereum.as_asset_id()];
            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum, Chain::Solana]);

            let _ = GemSwapService::mock(store.clone()).suggest_pair(wallet, None, None).await.unwrap();

            let action = GemAssetAction::SwapReceive;
            let asset_requests = store.asset_requests.lock().unwrap().clone();
            assert_eq!(asset_requests.len(), 2, "{asset_requests:?}");
            assert_eq!(asset_requests[0], rules::pay_candidate_filters());
            assert!(asset_requests[1].starts_with(&action.filters()), "{:?}", asset_requests[1]);
            assert_eq!(store.recent_requests.lock().unwrap().clone(), vec![(action.recent_activity_types(), action.filters())]);
        });
    }
}
