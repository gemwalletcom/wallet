use std::time::Instant;

use primitives::{TransactionInputType, Wallet};
use swapper::{Quote, SwapperError};

use super::error::sign_error;
use super::{GemConfirmData, GemConfirmError, GemConfirmFeeLoad, GemConfirmInput, GemConfirmMetadata, GemConfirmTransferService, SendInput};
use crate::GemstoneError;
use crate::message::signer::MessageSigner;
use crate::models::custom_types::GemBigInt;
use crate::services::swap::GemSwapRequote;
use crate::services::swap::rules::minimum_amount;
use crate::services::transfer::GemTransferData;

#[derive(Debug, Clone)]
pub struct ConfirmSwapQuote {
    pub quote: Option<Quote>,
    pub quoted_at: Instant,
}

impl ConfirmSwapQuote {
    pub(super) fn initial(transfer: &GemTransferData, built_at: Instant) -> Option<Self> {
        match transfer.input_type {
            TransactionInputType::Swap { .. } => Some(Self { quote: None, quoted_at: built_at }),
            _ => None,
        }
    }

    pub(super) fn requoted(quote: Quote, now: Instant) -> Self {
        Self { quote: Some(quote), quoted_at: now }
    }
}

impl ConfirmSwapQuote {
    pub(super) fn needs_requote(&self, transfer: &GemTransferData, now: Instant) -> bool {
        let TransactionInputType::Swap { swap_data, .. } = &transfer.input_type else {
            return false;
        };
        if self.quote.is_none() && swap_data.data.permit2.is_some() {
            return true;
        }
        now.saturating_duration_since(self.quoted_at) >= swap_data.quote.provider_data.provider.mode().quote_lifetime()
    }
}

pub(super) fn max_swap_fit(confirm: &GemConfirmData, metadata: &GemConfirmMetadata, swap: Option<&ConfirmSwapQuote>) -> Option<GemBigInt> {
    let transfer = &confirm.input.transfer;
    let TransactionInputType::Swap { from_asset, .. } = &transfer.input_type else {
        return None;
    };
    if !transfer.use_max_amount || from_asset.id != metadata.fee_asset_balance.asset_id {
        return None;
    }
    let target = confirm.spendable_value(transfer.available_value(&metadata.asset_balance)) - &confirm.fee.fee - confirm.fee.reserve();
    let first_fit = swap.is_none_or(|swap| swap.quote.is_none());
    (target > GemBigInt::ZERO && (target < transfer.value || (first_fit && target != transfer.value))).then_some(target)
}

fn with_provider_minimum(mut transfer: GemTransferData, value: GemBigInt, error: SwapperError) -> Result<GemTransferData, SwapperError> {
    let Some(minimum) = minimum_amount(Some(&error)).filter(|minimum| *minimum > value) else {
        return Err(error);
    };
    let TransactionInputType::Swap { swap_data, .. } = &mut transfer.input_type else {
        return Err(error);
    };
    swap_data.quote.min_from_value = minimum.to_biguint();
    Ok(GemTransferData { value, ..transfer })
}

impl GemConfirmTransferService {
    pub(super) async fn refreshed_swap(&self, wallet: &Wallet, transfer: GemTransferData, swap: Option<ConfirmSwapQuote>, now: Instant) -> Result<(GemTransferData, Option<ConfirmSwapQuote>), GemConfirmError> {
        let Some(swap) = swap else {
            return Ok((transfer, None));
        };
        if !swap.needs_requote(&transfer, now) {
            return Ok((transfer, Some(swap)));
        }
        let GemSwapRequote { quote, transfer } = self.swap.requote(wallet, &transfer).await?;
        Ok((transfer, Some(ConfirmSwapQuote::requoted(quote, now))))
    }

    pub(super) async fn fitted_max_swap(&self, wallet: &Wallet, fee: &GemConfirmFeeLoad, swap: Option<ConfirmSwapQuote>, now: Instant) -> Result<Option<(GemTransferData, Option<ConfirmSwapQuote>)>, GemConfirmError> {
        let transfer = &fee.confirm_data.input.transfer;
        let Some(value) = max_swap_fit(&fee.confirm_data, &fee.metadata, swap.as_ref()) else {
            return Ok(None);
        };
        if !self.swap.leaves_no_dust(wallet, transfer) {
            return Ok(None);
        }
        Ok(Some(match self.swap.requote_at(wallet, transfer, &value).await {
            Ok(GemSwapRequote { quote, transfer }) => (transfer, Some(ConfirmSwapQuote::requoted(quote, now))),
            Err(error) => (with_provider_minimum(transfer.clone(), value, error)?, swap),
        }))
    }

    pub(super) async fn with_signed_permit(&self, input: SendInput, keystore_id: &str, password: &[u8]) -> Result<SendInput, GemConfirmError> {
        let transfer = &input.confirm.input.transfer;
        let (Some(quote), Some(approval)) = (&input.swap_quote, transfer.input_type.get_swap_data().ok().and_then(|swap| swap.data.permit2.clone())) else {
            return Ok(input);
        };
        let input_type = &transfer.input_type;
        let account = &input.confirm.input.from;
        let transfer = self
            .swap
            .transfer_with_permit(&input.wallet, quote, transfer, &approval, |message| {
                let signature = MessageSigner::new(message).sign_with_keystore(self.keystore.clone(), keystore_id.to_string(), account, std::slice::from_ref(&account.address), password.to_vec());
                primitives::hex::decode_hex(&signature.map_err(|error| sign_error(input_type, error))?).map_err(|error| sign_error(input_type, GemstoneError::AnyError { msg: error.to_string() }))
            })
            .await?;
        Ok(SendInput {
            confirm: GemConfirmData {
                input: GemConfirmInput { transfer, ..input.confirm.input },
                ..input.confirm
            },
            ..input
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use futures::executor::block_on;
    use primitives::swap::{Permit2ApprovalData, SwapData};
    use primitives::{Asset, Chain, Currency, SwapProvider, TransactionFee, TransactionInputType, Wallet};
    use swapper::testkit::MockSwapper;
    use swapper::{Quote, QuoteDataInput, QuoteRequest, SwapAmountMode, SwapperError, SwapperProvider};

    use super::*;
    use crate::services::confirm::GemTransferAmountResult;
    use crate::services::confirm::testkit::{ConfirmTestkit, broadcast_failed, mock_swap_transfer};
    use crate::services::swap::GemSwapService;

    #[test]
    fn test_a_max_swap_of_the_fee_asset_is_fitted_to_what_leaves_the_wallet() {
        use primitives::known_assets::{TEMPO_PATHUSD, TEMPO_USDT0};
        use primitives::{FeeOption, TransactionLoadMetadata, UTXO};
        use std::collections::HashMap;
        let swap = |from_asset: Asset, use_max_amount: bool, value: u32| {
            let mut confirm = GemConfirmData::mock(
                from_asset.chain(),
                TransactionInputType::Swap {
                    from_asset,
                    to_asset: Asset::mock_erc20(),
                    swap_data: SwapData::mock_with_provider(SwapProvider::UniswapV3),
                },
            );
            confirm.input.transfer.use_max_amount = use_max_amount;
            confirm.input.transfer.value = value.into();
            confirm.fee.fee = 10.into();
            confirm
        };
        let balance = |asset: &Asset| GemConfirmMetadata::mock(&asset.id, 1_000);
        let (eth, btc) = (Asset::mock_eth(), Asset::mock_btc());

        assert_eq!(
            max_swap_fit(&swap(eth.clone(), true, 995), &balance(&eth), None),
            Some(990.into()),
            "the reserve the quote kept back becomes everything but the fee"
        );
        assert_eq!(max_swap_fit(&swap(btc.clone(), true, 1_000), &balance(&btc), None), Some(990.into()), "a full balance quote becomes everything but the fee");
        let mut holds_reserve = swap(btc.clone(), true, 1_000);
        holds_reserve.fee.options = HashMap::from([(FeeOption::Reserve, 100.into())]);
        assert_eq!(max_swap_fit(&holds_reserve, &balance(&btc), None), Some(890.into()), "a reserve the swap holds stays in the wallet too");
        assert_eq!(max_swap_fit(&swap(eth.clone(), true, 990), &balance(&eth), None), None, "an amount that already fits is left alone");
        assert_eq!(max_swap_fit(&swap(eth.clone(), false, 500), &balance(&eth), None), None, "only a max amount is fitted");
        assert_eq!(max_swap_fit(&swap(Asset::mock_erc20(), true, 995), &balance(&eth), None), None, "a token pays its fee in the coin");
        let pending_deposit = GemConfirmData {
            metadata: TransactionLoadMetadata::Bitcoin { utxos: vec![UTXO::mock_with_value(600)] },
            ..swap(btc.clone(), true, 1_000)
        };
        assert_eq!(max_swap_fit(&pending_deposit, &balance(&btc), None), Some(590.into()), "a coin still pending is not spent, so it is not quoted");

        let usdt0 = TEMPO_USDT0.clone();
        assert_eq!(max_swap_fit(&swap(usdt0.clone(), true, 1_000), &balance(&usdt0), None), Some(990.into()), "a token that pays its own fee leaves room for it");
        assert_eq!(
            max_swap_fit(&swap(usdt0.clone(), true, 1_000), &GemConfirmMetadata::mock_with_fee(&usdt0.id, 1_000, &TEMPO_PATHUSD.id, 500), None),
            None,
            "a token whose fee another token pays swaps all of it"
        );
        let mut fee_eats_balance = swap(eth.clone(), true, 995);
        fee_eats_balance.fee.fee = 1_000.into();
        assert_eq!(max_swap_fit(&fee_eats_balance, &balance(&eth), None), None, "a fee that eats the balance is left to the amount check");

        let request = swapper::testkit::mock_quote(eth.id.clone().into(), Asset::mock_erc20().id.into());
        let fitted = ConfirmSwapQuote::requoted(Quote::mock_with_request(&request), Instant::now());
        assert_eq!(
            max_swap_fit(&swap(eth.clone(), true, 980), &balance(&eth), Some(&fitted)),
            None,
            "a fee that falls after the fit does not ask the provider again"
        );
        assert_eq!(
            max_swap_fit(&swap(eth.clone(), true, 995), &balance(&eth), Some(&fitted)),
            Some(990.into()),
            "a fee that rises past the fitted amount fits it again"
        );
    }

    fn max_swap_load(from_asset: &Asset, swap_data: SwapData, value: u32) -> GemConfirmFeeLoad {
        let mut confirm = GemConfirmData::mock(
            from_asset.chain(),
            TransactionInputType::Swap {
                from_asset: from_asset.clone(),
                to_asset: Asset::mock_erc20(),
                swap_data,
            },
        );
        confirm.input.transfer.use_max_amount = true;
        confirm.input.transfer.value = value.into();
        confirm.fee = TransactionFee {
            fee_asset: from_asset.id.clone(),
            ..TransactionFee::mock_with_fee(10)
        };
        confirm.fee_load(GemConfirmMetadata::mock(&from_asset.id, 1_000), from_asset.clone(), Currency::USD)
    }

    async fn fitted_max_swap(load: GemConfirmFeeLoad, amount_mode: SwapAmountMode, response: fn(&QuoteRequest) -> Result<Quote, SwapperError>, now: Instant) -> (GemConfirmFeeLoad, Option<ConfirmSwapQuote>, Vec<QuoteDataInput>) {
        let (fitted, swap, builds) = fit(&load, amount_mode, response, now).await.unwrap();
        let fitted = fitted.map_or(load.clone(), |transfer| {
            let confirm_data = GemConfirmData {
                input: GemConfirmInput { transfer, ..load.confirm_data.input.clone() },
                ..load.confirm_data.clone()
            };
            confirm_data.fee_load(load.metadata.clone(), load.fee_asset.clone(), Currency::USD)
        });
        (fitted, swap, builds)
    }

    async fn fit(
        load: &GemConfirmFeeLoad,
        amount_mode: SwapAmountMode,
        response: fn(&QuoteRequest) -> Result<Quote, SwapperError>,
        now: Instant,
    ) -> Result<(Option<GemTransferData>, Option<ConfirmSwapQuote>, Vec<QuoteDataInput>), GemConfirmError> {
        let TransactionInputType::Swap { from_asset, swap_data, .. } = &load.confirm_data.input.transfer.input_type else {
            panic!("a swap is fitted");
        };
        let swapper = MockSwapper::new(swap_data.quote.provider_data.provider, response).with_amount_mode(amount_mode);
        let builds = swapper.builds();
        let wallet = Wallet::mock_with_chains(&[from_asset.chain(), Chain::Ethereum]);
        let testkit = ConfirmTestkit::with_swap(wallet.clone(), Arc::new(GemSwapService::mock_with_swappers(vec![Box::new(swapper)])));
        let fitted = Box::pin(testkit.service.fitted_max_swap(&wallet, load, None, now)).await?;
        let built = builds.lock().unwrap().clone();
        Ok(match fitted {
            Some((transfer, swap)) => (Some(transfer), swap, built),
            None => (None, None, built),
        })
    }

    fn quoted(request: &QuoteRequest) -> Result<Quote, SwapperError> {
        Ok(Quote::mock_with_request(request))
    }

    fn sent(fee: &GemConfirmFeeLoad) -> Option<(GemBigInt, GemBigInt)> {
        match &fee.fee.amount {
            GemTransferAmountResult::Amount { amount } => Some((amount.value.clone(), amount.network_fee.clone())),
            GemTransferAmountResult::Error { .. } => None,
        }
    }

    #[test]
    fn test_a_max_swap_that_needs_the_exact_amount_is_asked_again_for_everything_but_the_fee() {
        block_on(async {
            let reserved = max_swap_load(&Asset::mock_eth(), SwapData::mock_with_provider(SwapProvider::UniswapV3), 995);
            assert_eq!(sent(&reserved), None, "the reserve the swap screen kept back is less than the fee, so the amount does not fit yet");

            let now = Instant::now();
            let (fitted, swap, builds) = fitted_max_swap(reserved, SwapAmountMode::Fixed, quoted, now).await;

            let swap = swap.unwrap();
            assert_eq!(swap.quote.unwrap().request.value, 990u32.into(), "the provider is asked again for everything but the fee");
            assert_eq!(swap.quoted_at, now, "the fitted quote is the one the screen holds from now on");
            assert_eq!(fitted.confirm_data.input.transfer.value, 990.into());
            assert_eq!(sent(&fitted), Some((990.into(), 10.into())), "what leaves the wallet plus the fee is the whole balance");
            assert_eq!(builds, vec![QuoteDataInput::None]);
        });
    }

    #[test]
    fn test_a_max_deposit_is_asked_again_for_everything_but_the_fee_only_where_its_provider_takes_any_amount() {
        block_on(async {
            for from_asset in [Asset::mock_btc(), Asset::from_chain(Chain::Tron)] {
                let deposit = max_swap_load(&from_asset, SwapData::mock_transfer(SwapProvider::Thorchain, "1000", "1", "vault"), 1_000);
                let (fitted, _, builds) = fitted_max_swap(deposit, SwapAmountMode::Flexible, quoted, Instant::now()).await;
                assert_eq!(fitted.confirm_data.input.transfer.value, 990.into(), "{}: the minimum is quoted for what reaches the vault", from_asset.symbol);
                assert_eq!(builds.len(), 1);
            }

            let exact = max_swap_load(&Asset::from_chain(Chain::Sui), SwapData::mock_transfer(SwapProvider::SwapsXyz, "1000", "1", "vault"), 1_000);
            let (kept, _, builds) = fitted_max_swap(exact, SwapAmountMode::Fixed, quoted, Instant::now()).await;
            assert_eq!(kept.confirm_data.input.transfer.value, 1_000.into(), "an exact-amount provider keeps the reserve its network needs");
            assert!(builds.is_empty());
        });
    }

    #[test]
    fn test_a_max_swap_whose_fitted_amount_is_under_the_provider_minimum_shows_that_minimum() {
        block_on(async {
            let below = |_: &QuoteRequest| Err(SwapperError::InputAmountError { min_amount: Some("995".to_string()) });
            for swap_data in [SwapData::mock_transfer(SwapProvider::Thorchain, "1000", "1", "vault"), SwapData::mock_with_provider(SwapProvider::Thorchain)] {
                let (fee, _, _) = fitted_max_swap(max_swap_load(&Asset::mock_btc(), swap_data, 1_000), SwapAmountMode::Flexible, below, Instant::now()).await;

                let transfer = &fee.confirm_data.input.transfer;
                assert_eq!(transfer.value, 990.into());
                assert_eq!(transfer.input_type.get_swap_data().unwrap().quote.min_from_value, Some(995u32.into()), "the provider's minimum is held with the quote");
                let GemTransferAmountResult::Error {
                    error: GemConfirmError::BelowSwapMinimum { provider, requirement, .. },
                } = fee.fee.amount
                else {
                    panic!("the provider's minimum is shown: {:?}", fee.fee.amount);
                };
                assert_eq!(provider, SwapperProvider::Thorchain);
                assert_eq!((requirement.required, requirement.available), (995.into(), 990.into()));
            }
        });
    }

    #[test]
    fn test_a_max_swap_refused_at_a_minimum_it_already_meets_keeps_no_stale_deposit() {
        block_on(async {
            let refused = |_: &QuoteRequest| Err(SwapperError::InputAmountError { min_amount: Some("985".to_string()) });
            let load = max_swap_load(&Asset::mock_btc(), SwapData::mock_transfer(SwapProvider::Thorchain, "1000", "1", "vault"), 1_000);

            let result = fit(&load, SwapAmountMode::Flexible, refused, Instant::now()).await;

            assert!(result.is_err(), "the deposit quoted for the whole balance is never kept for the fitted amount");
        });
    }

    #[test]
    fn test_a_confirm_swap_quote_is_asked_again_past_its_provider_lifetime_or_once_for_a_pending_permit() {
        use primitives::swap::{Permit2ApprovalData, SwapData, SwapQuoteData};
        use std::time::Duration;
        use swapper::Quote;
        let swap = |provider: primitives::SwapProvider, permit2: Option<Permit2ApprovalData>| {
            GemTransferData::mock(TransactionInputType::Swap {
                from_asset: Asset::mock_eth(),
                to_asset: Asset::mock_erc20(),
                swap_data: SwapData {
                    data: SwapQuoteData { permit2, ..SwapQuoteData::mock() },
                    ..SwapData::mock_with_provider(provider)
                },
            })
        };
        let built_at = Instant::now();
        let unquoted = ConfirmSwapQuote::initial(&swap(primitives::SwapProvider::UniswapV3, None), built_at).unwrap();
        let quoted = ConfirmSwapQuote::requoted(Quote::mock_with_provider(primitives::SwapProvider::UniswapV3, "1"), built_at);
        let on_chain = swap(primitives::SwapProvider::UniswapV3, None);
        let cross_chain = swap(primitives::SwapProvider::NearIntents, None);
        let permit_pending = swap(primitives::SwapProvider::UniswapV3, Some(Permit2ApprovalData::mock()));

        assert!(!unquoted.needs_requote(&on_chain, built_at + Duration::from_secs(59)), "a fee change right after opening asks nothing");
        assert!(unquoted.needs_requote(&on_chain, built_at + Duration::from_secs(60)), "an on-chain quote lives one minute");
        assert!(!quoted.needs_requote(&cross_chain, built_at + Duration::from_secs(299)), "a cross-chain quote keeps its deposit address for five minutes");
        assert!(quoted.needs_requote(&cross_chain, built_at + Duration::from_secs(300)));
        assert!(unquoted.needs_requote(&permit_pending, built_at), "a pending permit needs a quote to rebuild with, once");
        assert!(!quoted.needs_requote(&permit_pending, built_at));
        assert!(
            ConfirmSwapQuote::initial(&GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_eth() }), built_at).is_none(),
            "only a swap holds a quote"
        );
    }

    #[test]
    fn test_a_swap_load_asks_its_provider_again_for_the_transfer_it_holds() {
        block_on(async {
            let swapper = MockSwapper::new(SwapperProvider::UniswapV3, |request| Ok(Quote::mock_with_request(request))).with_pending_permit(Permit2ApprovalData::mock());
            let builds = swapper.builds();
            let wallet = Wallet::mock_with_chains(&[Chain::Ethereum]);
            let testkit = ConfirmTestkit::with_swap(wallet.clone(), Arc::new(GemSwapService::mock_with_swappers(vec![Box::new(swapper)])));
            let transfer = mock_swap_transfer(&wallet.accounts[0].address, None);

            let built_at = Instant::now();
            let unquoted = ConfirmSwapQuote::initial(&transfer, built_at).unwrap();

            let (refreshed, swap) = testkit.service.refreshed_swap(&wallet, transfer.clone(), Some(unquoted.clone()), built_at + Duration::from_secs(60)).await.unwrap();

            let swap = swap.unwrap();
            let quote = swap.quote.unwrap();
            assert_eq!(swap.quoted_at, built_at + Duration::from_secs(60), "the quote's age restarts at the re-quote");
            assert_eq!(quote.request.value, 5u32.into(), "the provider is asked for the amount the transfer carries");
            assert_eq!(quote.data.provider.id, SwapperProvider::UniswapV3);
            assert_eq!(builds.lock().unwrap().clone(), vec![QuoteDataInput::None], "a load builds without a signature");
            assert_eq!(
                refreshed.input_type.get_swap_data().unwrap().data.permit2,
                Some(Permit2ApprovalData::mock()),
                "the pending permit the provider reports rides in the refreshed data"
            );
            assert_eq!(refreshed.input_type.get_swap_data().unwrap().quote.from_value, 5u32.into());

            let (kept, swap) = testkit.service.refreshed_swap(&wallet, transfer.clone(), Some(unquoted), built_at).await.unwrap();
            let swap = swap.unwrap();
            assert!(swap.quote.is_none() && swap.quoted_at == built_at, "a quote younger than its lifetime is kept as it is");
            assert_eq!(kept.input_type.get_swap_data().unwrap().data, transfer.input_type.get_swap_data().unwrap().data);
            assert_eq!(builds.lock().unwrap().len(), 1, "nothing was built for the kept quote");
        });
    }

    #[test]
    fn test_a_submit_signs_a_pending_permit_and_rebuilds_with_it_under_the_same_password_read() {
        block_on(async {
            let swapper = MockSwapper::new(SwapperProvider::UniswapV3, |request| Ok(Quote::mock_with_request(request)));
            let builds = swapper.builds();
            let testkit = ConfirmTestkit::with_swap(Wallet::mock_with_chains(&[Chain::Ethereum]), Arc::new(GemSwapService::mock_with_swappers(vec![Box::new(swapper)])));
            let wallet = testkit.keystore_wallet();
            let transfer = mock_swap_transfer(&wallet.accounts[0].address, Some(Permit2ApprovalData::mock()));
            let quote = Quote::mock_with_request(&crate::services::swap::rules::requote_request(&wallet, &transfer, &transfer.value).unwrap().1);

            let error = Box::pin(testkit.service.submit(SendInput::mock_signed_by(wallet, transfer, Some(quote)))).await.unwrap_err();

            assert_eq!(testkit.passwords.create_requests.lock().unwrap().clone(), vec![false], "the permit and the transaction share one password read");
            let builds = builds.lock().unwrap().clone();
            let [QuoteDataInput::Permit2(permit)] = builds.as_slice() else {
                panic!("the swap is rebuilt once, with the signed permit: {builds:?}");
            };
            assert_eq!(permit.permit_single.details.token, Permit2ApprovalData::mock().token);
            assert_eq!(permit.permit_single.details.nonce, Permit2ApprovalData::mock().permit2_nonce);
            assert_eq!(permit.signature.len(), 65);
            assert!(broadcast_failed(&error), "signing succeeded and only the broadcast failed: {error:?}");
        });
    }

    #[test]
    fn test_a_submit_signs_the_loaded_swap_data_when_no_permit_is_pending() {
        block_on(async {
            let swapper = MockSwapper::new(SwapperProvider::UniswapV3, |request| Ok(Quote::mock_with_request(request)));
            let builds = swapper.builds();
            let testkit = ConfirmTestkit::with_swap(Wallet::mock_with_chains(&[Chain::Ethereum]), Arc::new(GemSwapService::mock_with_swappers(vec![Box::new(swapper)])));
            let wallet = testkit.keystore_wallet();
            let transfer = mock_swap_transfer(&wallet.accounts[0].address, None);
            let quote = Quote::mock_with_request(&crate::services::swap::rules::requote_request(&wallet, &transfer, &transfer.value).unwrap().1);

            let error = Box::pin(testkit.service.submit(SendInput::mock_signed_by(wallet, transfer, Some(quote)))).await.unwrap_err();

            assert!(builds.lock().unwrap().is_empty(), "the data the screen loaded is what gets signed");
            assert_eq!(testkit.passwords.create_requests.lock().unwrap().clone(), vec![false]);
            assert!(broadcast_failed(&error), "signing succeeded and only the broadcast failed: {error:?}");
        });
    }
}
