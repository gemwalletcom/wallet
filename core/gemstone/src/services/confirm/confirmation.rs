use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use primitives::{AssetId, SimulationResult, Wallet};

use super::{
    ConfirmRequest, ConfirmSession, ConfirmState, ConfirmSwapQuote, ConfirmTransaction, GemConfirmError, GemConfirmFeeLoad, GemConfirmInput, GemConfirmLoad, GemConfirmLoadOptions, GemConfirmSnapshot, GemConfirmTransferService,
    GemConfirmViewState, GemNetworkFeeChange, GemSubmitOutcome,
};
use super::{header, view_state};
use crate::services::amount::model::GemNumberFormat;
use crate::services::transfer::GemTransferData;
use crate::services::wallet::GemKeystoreAuthentication;

#[derive(uniffi::Object)]
pub struct GemConfirmation {
    service: Arc<GemConfirmTransferService>,
    wallet: Wallet,
    simulation: Option<SimulationResult>,
    format: GemNumberFormat,
    session: Mutex<ConfirmSession>,
    created_at: Instant,
    authentication: GemKeystoreAuthentication,
}

impl GemConfirmation {
    pub(super) fn new(service: Arc<GemConfirmTransferService>, wallet: Wallet, transfer: GemTransferData, simulation: Option<SimulationResult>, format: GemNumberFormat) -> Self {
        Self {
            authentication: service.authentication(),
            service,
            wallet,
            simulation,
            format,
            session: Mutex::new(ConfirmSession::new(&transfer)),
            created_at: Instant::now(),
        }
    }

    fn session(&self) -> MutexGuard<'_, ConfirmSession> {
        self.session.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    async fn load_screen(&self, transfer: GemTransferData, held: GemConfirmLoad, swap_quote: Option<ConfirmSwapQuote>, request: &ConfirmRequest) -> Result<(ConfirmRequest, Box<ConfirmState>), GemConfirmError> {
        self.service.confirm().validate_account_control(&self.wallet.id, &transfer.input_type)?;
        if transfer.verification().is_some() {
            return Ok((request.clone(), Box::new(ConfirmState::preloaded(held))));
        }
        let now = Instant::now();
        let (transfer, swap_quote) = Box::pin(self.service.refreshed_swap(&self.wallet, transfer, swap_quote, self.created_at, now)).await?;
        let input = self.service.confirm_input(self.wallet.clone(), transfer)?;
        let requested = async {
            match &self.simulation {
                Some(simulation) => Some(self.service.simulation_state(input.transfer.input_type.clone(), simulation.clone()).await),
                None => None,
            }
        };
        let (fee, fee_assets, requested) = futures::join!(Box::pin(self.load_fee(&input, &request.options)), Box::pin(self.service.fee_assets(&self.wallet.id, &input.transfer)), Box::pin(requested));
        let (fee, fee_assets) = (fee?, fee_assets?);
        let options = request.options.with_held_fee_asset(&fee.fee_asset.id, &fee_assets);
        let fee = match options == request.options {
            true => fee,
            false => Box::pin(self.load_fee(&input, &options)).await?,
        };
        let (fee, swap_quote) = match Box::pin(self.service.fitted_max_swap(&self.wallet, &fee, swap_quote.clone(), now)).await? {
            Some((transfer, swap_quote)) => (Box::pin(self.load_fee(&GemConfirmInput { transfer, ..input }, &options)).await?, swap_quote),
            None => (fee, swap_quote),
        };
        let simulation = match (requested, &fee.data.simulation) {
            (Some(requested), _) => Some(requested?),
            (None, Some(simulation)) => Some(Box::pin(self.service.simulation_state(fee.data.input.transfer.input_type.clone(), simulation.clone())).await?),
            (None, None) => None,
        };
        let state = ConfirmState {
            load: GemConfirmLoad {
                fee_asset: fee.fee_asset,
                metadata: fee.metadata,
                fee_assets,
                simulation: simulation.unwrap_or(held.simulation),
                address_name: held.address_name,
            },
            transaction: Some(ConfirmTransaction {
                data: fee.data,
                fee: fee.fee,
                amount: fee.amount,
                swap_quote,
            }),
        };
        Ok((ConfirmRequest { id: request.id, options }, Box::new(state)))
    }

    async fn preload_transfer(&self, transfer: GemTransferData) -> Result<GemConfirmLoad, GemConfirmError> {
        let GemConfirmInput { transfer, .. } = self.service.confirm_input(self.wallet.clone(), transfer)?;
        self.service.state(self.wallet.id.clone(), &transfer, self.simulation.clone()).await
    }

    fn view_state(&self, session: &ConfirmSession) -> GemConfirmViewState {
        view_state::view_state(session, &self.wallet, self.simulation.as_ref(), self.service.get_currency(), self.authentication, |chain, address| {
            self.service.address_url(chain, address)
        })
    }

    async fn load_fee(&self, input: &GemConfirmInput, options: &GemConfirmLoadOptions) -> Result<GemConfirmFeeLoad, GemConfirmError> {
        match Box::pin(self.service.confirm().load(&self.wallet.id, input, options, self.service.get_currency())).await {
            Ok(fee) => Ok(fee),
            Err(error) => Err(Box::pin(self.service.insufficient_funds(self.wallet.id.clone(), &input.transfer)).await.unwrap_or(error)),
        }
    }
}

#[uniffi::export]
impl GemConfirmation {
    pub fn snapshot(&self) -> GemConfirmSnapshot {
        let session = self.session();
        GemConfirmSnapshot {
            revision: session.request.id,
            is_sending: session.is_sending(),
            transfer: session.transfer.clone(),
            action: session.action(),
            header: header::header(&session, self.simulation.as_ref(), self.service.get_currency()),
            view_state: self.view_state(&session),
            network_fee: view_state::network_fee_screen(&session, self.service.get_currency(), self.format.clone()),
        }
    }

    pub fn reload(&self) {
        self.session().on_reload();
    }

    pub fn refresh(&self) {
        self.session().on_refresh();
    }

    pub fn change_fee(&self, change: GemNetworkFeeChange) {
        self.session().on_fee_change(change);
    }

    pub fn select_payment_asset(&self, asset_id: AssetId) {
        self.session().on_payment_asset(asset_id);
    }

    pub fn sheet_shown(&self, revision: u64) {
        self.session().on_sheet_shown(revision);
    }

    pub async fn preload(&self, revision: u64) {
        let pick = self.session().payment_pick(revision);
        if let Some((link, asset_id)) = pick {
            let result = Box::pin(self.service.payment().select_asset(&link, &self.wallet, asset_id)).await;
            let mut session = self.session();
            match result {
                Ok(transfer) => session.on_payment_quoted(revision, transfer),
                Err(error) => return session.on_load_failed(revision, error.into()),
            }
        }
        let Some(transfer) = self.session().transfer_to_preload(revision).cloned() else {
            return;
        };
        let result = self.preload_transfer(transfer).await;
        let mut session = self.session();
        match result {
            Ok(load) => session.on_preloaded(revision, load),
            Err(error) => session.on_load_failed(revision, error),
        }
    }

    pub async fn load(&self, revision: u64) {
        let (request, transfer, held, quote) = {
            let session = self.session();
            let (Some(request), Some(state)) = (session.loading(revision), &session.state) else {
                return;
            };
            (request.clone(), session.transfer.clone(), state.load.clone(), state.transaction.as_ref().and_then(|transaction| transaction.swap_quote.clone()))
        };
        let result = Box::pin(self.load_screen(transfer, held, quote, &request)).await;
        let mut session = self.session();
        match result {
            Ok((request, state)) => session.on_loaded(request, *state),
            Err(error) => session.on_load_failed(request.id, error),
        }
    }

    pub fn prepare_submit(&self, revision: u64) -> bool {
        self.session().on_prepare_submit(revision, &self.wallet, self.simulation.as_ref())
    }

    pub fn cancel_submit(&self) {
        self.session().on_submit_cancelled();
    }

    pub async fn submit(&self) -> GemSubmitOutcome {
        let Some(input) = self.session().on_submit() else {
            return GemSubmitOutcome::Skipped;
        };
        let result = Box::pin(self.service.submit(input)).await;
        self.session().on_submitted(result)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use futures::executor::block_on;
    use num_bigint::BigInt;
    use primitives::currency::Currency;
    use primitives::known_assets::{TEMPO_PATHUSD, TEMPO_USDT0};
    use primitives::testkit::signer_mock::{TEST_EVM_RECIPIENT, TEST_EVM_SENDER};
    use primitives::{
        Account, AccountStatuses, AddressName, AddressStatus, AddressType, Asset, AssetId, Chain, FeePriority, NFTAsset, PaymentInvoice, PaymentQuote, SimulationBalanceChange, SimulationResult, SimulationWarning, SwapData, TransactionInputType, TransferDataExtra,
        VerificationStatus, Wallet, WalletId,
    };

    use super::super::error::{GemConfirmErrorDisplay, GemConfirmErrorSheet};
    use super::super::model::{GemApprovalValue, GemConfirmAction, GemConfirmDetails, GemConfirmFeeSelection, GemConfirmFeeValue, GemConfirmRowContent, GemConfirmRowLink, GemConfirmSection, GemFeeRateKind, GemSimulationValue};
    use super::super::session::ConfirmPhase;
    use super::super::testkit::{ConfirmTestkit, TEST_TRON_RECIPIENT, mock_bitcoin_transfer, mock_tempo_transfer, mock_tron_dapp_transfer, mock_tron_transfer, mock_tron_wallet, mock_unlimited_approval_simulation};
    use super::*;
    use crate::models::button::GemButtonState;
    use crate::models::list::GemListRow;
    use crate::models::placeholder::EMPTY_VALUE;
    use crate::services::assets::icon::asset_icon;
    use crate::services::assets::model::GemValueHeader;
    use crate::services::assets::rules::default_asset_basic;
    use crate::services::balance::GemBalanceRequirement;
    use crate::services::localization::GemLocalizedText;
    use crate::services::simulation::warning_rows;
    use crate::services::swap::model::swap_quote_details;
    use crate::services::transactions::model::GemTransactionHeader;
    use crate::services::wallet::model::wallet_row;
    use crate::testkit::TestAlienProvider;

    fn current(confirmation: &GemConfirmation) -> ConfirmSession {
        confirmation.session().clone()
    }

    async fn preload(confirmation: &GemConfirmation) -> GemConfirmLoad {
        confirmation.preload(confirmation.snapshot().revision).await;
        current(confirmation).load().cloned().unwrap()
    }

    async fn load(confirmation: &GemConfirmation) -> ConfirmSession {
        let revision = confirmation.snapshot().revision;
        confirmation.preload(revision).await;
        confirmation.load(revision).await;
        current(confirmation)
    }

    fn details(state: &GemConfirmViewState) -> Vec<GemConfirmRowContent> {
        state
            .sections
            .iter()
            .find_map(|section| match section {
                GemConfirmSection::Details { rows } => Some(rows.clone()),
                _ => None,
            })
            .unwrap_or_default()
    }

    fn recipient(state: &GemConfirmViewState) -> Option<GemLocalizedText> {
        details(state).into_iter().find_map(|row| match row {
            GemConfirmRowContent::Recipient { row } => Some(row.text),
            _ => None,
        })
    }

    #[test]
    fn test_request_wallet_balances_ignore_selected_wallet() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let selected_wallet = Wallet {
                id: WalletId::Multicoin("other-wallet".into()),
                ..Wallet::mock()
            };
            let testkit = ConfirmTestkit::with_selected_wallet(wallet.clone(), selected_wallet);
            let confirmation = testkit.confirmation(mock_tron_transfer(0.into()), None);

            let preloaded = preload(&confirmation).await;

            assert!(
                details(&confirmation.snapshot().view_state)
                    .iter()
                    .any(|content| matches!(content, GemConfirmRowContent::Row { row: GemListRow::Wallet { wallet: sender, .. } } if *sender == wallet_row(wallet.clone()))),
                "the sender is the wallet the request came for"
            );
            assert_eq!(preloaded.metadata.asset_balance.available, 100u32.into());
            assert_eq!(preloaded.metadata.fee_asset_balance.available, 100u32.into());
            assert_eq!(*testkit.balances.requests.lock().unwrap(), vec![wallet.id.clone()]);

            load(&confirmation).await;
            assert_eq!(*testkit.balances.requests.lock().unwrap(), vec![wallet.id.clone(), wallet.id]);
            assert!(testkit.balances.balance_writes.lock().unwrap().is_empty(), "confirming reads balances and never writes them");
            assert!(testkit.balances.enable_writes.lock().unwrap().is_empty());
        });
    }

    #[test]
    fn test_a_screen_that_loaded_nothing_shows_its_recipient_and_no_fee_options() {
        block_on(async {
            let testkit = ConfirmTestkit::new(mock_tron_wallet());
            let confirmation = testkit.confirmation(mock_tron_transfer(10.into()), None);

            let opened = confirmation.snapshot();
            assert!(recipient(&opened.view_state).is_some());
            assert_eq!(opened.network_fee, None);
            assert_eq!(opened.view_state.fee_row.link, GemConfirmRowLink::None);

            let failed = load(&confirmation).await;
            assert!(matches!(failed.phase, ConfirmPhase::Failed { .. }));
            assert_eq!(confirmation.snapshot().view_state.fee_row.link, GemConfirmRowLink::None);
        });
    }

    #[test]
    fn test_view_state_carries_the_sheet_a_load_failure_presents() {
        let testkit = ConfirmTestkit::new(mock_tron_wallet());
        let confirmation = testkit.confirmation(mock_tron_transfer(10.into()), None);
        let failed = |error: GemConfirmError| confirmation.view_state(&current(&confirmation).failed(error));

        let malicious = failed(GemConfirmError::ScanMalicious);

        assert_eq!(malicious.sections.last(), Some(&GemConfirmSection::NetworkFee), "the suspicious-address notice replaces the error row");
        assert_eq!(malicious.sheet.map(|info| info.sheet), Some(GemConfirmErrorSheet::Malicious));
        assert_eq!(failed(GemConfirmError::Offline).sheet, None, "an error without a sheet stays in its row");
    }

    #[test]
    fn test_an_externally_controlled_account_opens_its_warning_and_closes_confirm() {
        block_on(async {
            let wallet = Wallet::mock_with_accounts(vec![mock_tron_wallet().accounts[0].clone(), Account::mock(Chain::Ethereum, TEST_EVM_SENDER)]);
            let testkit = ConfirmTestkit::new(wallet.clone());
            let statuses = [
                AccountStatuses::mock(Chain::Tron, vec![AddressStatus::ExternallyControlled]),
                AccountStatuses::mock(Chain::Ethereum, vec![AddressStatus::SmartAccount7702]),
            ];
            testkit.wallet_preferences.set_account_statuses(wallet.id, &statuses).unwrap();
            let (tron, ethereum) = (Asset::from_chain(Chain::Tron), Asset::from_chain(Chain::Ethereum));
            let confirmation = |input_type| testkit.confirmation(GemTransferData::mock(input_type), None);
            let swap = |from_asset: &Asset, to_asset: &Asset| TransactionInputType::Swap {
                from_asset: from_asset.clone(),
                to_asset: to_asset.clone(),
                swap_data: SwapData::mock(),
            };
            let warning = GemConfirmErrorSheet::ExternallyControlledAccount { chain: Chain::Tron };

            for input_type in [
                TransactionInputType::Transfer { asset: tron.clone() },
                TransactionInputType::TransferNft {
                    asset: tron.clone(),
                    nft_asset: NFTAsset::mock(),
                },
                swap(&tron, &ethereum),
                swap(&ethereum, &tron),
            ] {
                let confirmation = confirmation(input_type.clone());
                load(&confirmation).await;
                let view_state = confirmation.snapshot().view_state;
                assert_eq!(view_state.button.state, GemButtonState::Disabled, "{input_type:?}");
                assert_eq!(view_state.sheet.map(|info| info.sheet), Some(warning.clone()), "{input_type:?}");
            }
            let smart_account = load(&confirmation(TransactionInputType::Transfer { asset: ethereum })).await;
            assert_ne!(smart_account.sheet(), Some(warning), "a smart account still signs");
        });
    }

    #[test]
    fn test_a_bitcoin_send_without_utxos_keeps_the_fee_options_above_its_balance_error() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(129_576, &[]);
            let confirmation = testkit.confirmation(mock_bitcoin_transfer(10_000.into()), None);

            let fee = load(&confirmation).await.state.unwrap().transaction.unwrap().data.fee.fee;
            let GemConfirmSnapshot { view_state, network_fee, .. } = confirmation.snapshot();

            assert_eq!(view_state.button.state, GemButtonState::Disabled);
            assert_eq!(view_state.fee_row.link, GemConfirmRowLink::Enabled);
            assert_eq!(
                network_fee.unwrap().rates.unwrap().rows.into_iter().map(|row| row.kind).collect::<Vec<_>>(),
                vec![GemFeeRateKind::Priority { priority: FeePriority::Normal }, GemFeeRateKind::Priority { priority: FeePriority::Fast }, GemFeeRateKind::Custom],
            );
            assert_eq!(
                view_state.sections.last(),
                Some(&GemConfirmSection::Error {
                    error: GemConfirmError::InsufficientBalance {
                        asset: Asset::mock_btc(),
                        requirement: GemBalanceRequirement::new(BigInt::from(10_000) + fee, 0.into()),
                    },
                    info: view_state.sheet.clone(),
                }),
                "the row opens the same sheet the load offers"
            );
            assert!(view_state.sheet.is_some());
        });
    }

    #[test]
    fn test_a_reload_starts_from_the_held_fee_asset() {
        block_on(async {
            let fee_loads = Arc::new(AtomicUsize::new(0));
            let testkit = ConfirmTestkit::with_tempo_node(fee_loads.clone());
            let confirmation = testkit.confirmation(mock_tempo_transfer(), None);

            assert_eq!(load(&confirmation).await.fee_asset(), TEMPO_USDT0.clone());
            assert_eq!(fee_loads.load(Ordering::SeqCst), 2, "the default fee token is not held, so the fee is loaded again with a held one");

            confirmation.refresh();
            load(&confirmation).await;
            assert_eq!(fee_loads.load(Ordering::SeqCst), 3, "a reload starts from the held fee token");
        });
    }

    #[test]
    fn test_a_reload_offers_a_fee_asset_received_while_confirm_is_open() {
        block_on(async {
            let testkit = ConfirmTestkit::with_tempo_node(Arc::new(AtomicUsize::new(0)));
            testkit.set_available(&TEMPO_USDT0.id, 0);
            let confirmation = testkit.confirmation(mock_tempo_transfer(), None);

            assert_eq!(load(&confirmation).await.action(), None);
            assert_eq!(confirmation.snapshot().network_fee.unwrap().fee_assets, vec![]);

            testkit.set_available(&TEMPO_USDT0.id, 5_000_000);
            confirmation.reload();
            let loaded = load(&confirmation).await;

            assert_eq!(loaded.action(), Some(GemConfirmAction::Execute));
            assert_eq!(loaded.fee_asset(), TEMPO_USDT0.clone());
        });
    }

    #[test]
    fn test_a_load_refreshes_the_fee_and_balances_and_keeps_the_rest_of_the_preload() {
        block_on(async {
            let warned = |message: &str| SimulationResult {
                warnings: vec![SimulationWarning::validation_error(message)],
                ..SimulationResult::default()
            };
            let name = AddressName::mock(TEST_EVM_RECIPIENT, "recipient.eth", AddressType::Address, VerificationStatus::Verified);
            for (request, shown) in [(None, "preload"), (Some(warned("request")), "request")] {
                let testkit = ConfirmTestkit::with_tempo_node(Arc::new(AtomicUsize::new(0)));
                let confirmation = testkit.confirmation(mock_tempo_transfer(), request);
                let mut held = preload(&confirmation).await;
                held.fee_asset = TEMPO_PATHUSD.clone();
                held.address_name = Some(name.clone());
                held.simulation.warnings = warning_rows(&warned("preload").warnings);
                confirmation.session().state = Some(ConfirmState::preloaded(held.clone()));
                testkit.set_available(&TEMPO_USDT0.id, 7_000_000);

                let ConfirmState { load, transaction } = load(&confirmation).await.state.unwrap();

                assert!(transaction.is_some());
                assert_eq!(held.metadata.asset_balance.available, 5_000_000u32.into());
                assert_eq!(load.metadata.asset_balance.available, 7_000_000u32.into(), "the load reads the balance again");
                assert_eq!(load.fee_asset, TEMPO_USDT0.clone(), "the fee names the asset that pays it");
                assert_eq!(load.fee_assets.first().map(|fee_asset| &fee_asset.row), Some(&load.fee_asset_row(Currency::USD)), "the picker shows the balance the load read");
                assert_eq!(load.address_name, Some(name.clone()), "the recipient's name comes from the preload");
                assert_eq!(load.simulation.warnings, warning_rows(&warned(shown).warnings), "only a new simulation replaces the held one");
            }
        });
    }

    #[test]
    fn test_a_fee_that_fails_the_load_sends_nothing_and_can_be_changed_back() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(2_000, &[2_000]);
            let transfer = GemTransferData {
                use_max_amount: true,
                ..mock_bitcoin_transfer(2_000.into())
            };
            let normal = GemConfirmFeeSelection::Priority { priority: transfer.default_fee_priority() };
            let confirmation = testkit.confirmation(transfer, None);
            load(&confirmation).await;
            let shown = confirmation.snapshot().revision;

            confirmation.change_fee(GemNetworkFeeChange::selection(GemConfirmFeeSelection::Custom { base_fee: None, rate: Some(170.into()) }));
            let failed = load(&confirmation).await;
            let GemConfirmSnapshot {
                revision, action, view_state, network_fee, ..
            } = confirmation.snapshot();

            assert_eq!(failed.load_error().map(GemConfirmError::display), Some(GemConfirmErrorDisplay::DustThreshold { chain: Chain::Bitcoin }));
            assert_eq!(action, Some(GemConfirmAction::Load));
            assert_eq!(view_state.fee_row.value, GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() });
            assert_eq!(view_state.fee_row.link, GemConfirmRowLink::Enabled, "the fee that failed is the one the user has to change");
            assert!(network_fee.unwrap().rates.is_some());
            assert!(!confirmation.prepare_submit(shown), "what was shown before the failed change is not signed");
            assert!(!confirmation.prepare_submit(revision));

            confirmation.change_fee(GemNetworkFeeChange::selection(normal));
            assert_eq!(load(&confirmation).await.action(), Some(GemConfirmAction::Execute));
        });
    }

    #[test]
    fn test_a_sending_screen_keeps_the_fee_row_closed() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.confirmation(mock_bitcoin_transfer(10_000.into()), None);
            let link = |session: &ConfirmSession| confirmation.view_state(session).fee_row.link;
            let ready = load(&confirmation).await;

            assert_eq!(link(&ready), GemConfirmRowLink::Enabled);
            assert_eq!(link(&ready.tapped()), GemConfirmRowLink::Disabled, "a new fee would reload the screen under the transaction being sent");
            assert_eq!(link(&ready.tapped().submitted().send_result(Err(GemConfirmError::Offline))), GemConfirmRowLink::Enabled);
        });
    }

    #[test]
    fn test_a_sending_screen_keeps_the_payment_asset_closed() {
        let testkit = ConfirmTestkit::new(Wallet::mock_with_chains(&[Chain::Ethereum]));
        let invoice = PaymentInvoice {
            quotes: [Chain::Ethereum, Chain::SmartChain].map(|chain| PaymentQuote::mock(AssetId::from_chain(chain))).to_vec(),
            ..PaymentInvoice::mock()
        };
        let confirmation = testkit.confirmation(GemTransferData::mock_payment(Asset::mock_eth(), invoice), None);
        let link = |session: &ConfirmSession| {
            details(&confirmation.view_state(session)).into_iter().find_map(|row| match row {
                GemConfirmRowContent::PaymentAsset { link, .. } => Some(link),
                _ => None,
            })
        };
        let loading = current(&confirmation);
        let ready = ConfirmSession {
            phase: ConfirmPhase::Ready,
            state: Some(ConfirmState::mock()),
            ..loading.clone()
        };

        assert_eq!(link(&loading), Some(GemConfirmRowLink::Disabled), "the row keeps its arrow while the screen loads");
        assert_eq!(link(&ready), Some(GemConfirmRowLink::Enabled));
        assert_eq!(link(&ready.tapped()), Some(GemConfirmRowLink::Disabled), "another asset would reload the screen under the payment being sent");
        assert_eq!(link(&ready.tapped().submitted().send_result(Err(GemConfirmError::Offline))), Some(GemConfirmRowLink::Enabled));
    }

    #[test]
    fn test_view_state_reads_the_authentication_once_per_screen() {
        let testkit = ConfirmTestkit::new(mock_tron_wallet());
        let confirmation = testkit.confirmation(mock_tron_transfer(10.into()), None);

        for _ in 0..3 {
            confirmation.snapshot();
        }

        assert_eq!(testkit.passwords.authentication_reads.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_view_state_picks_the_details_block_by_input_type() {
        let testkit = ConfirmTestkit::new(Wallet::mock_with_chains(&[Chain::Ethereum]));
        let (from_asset, to_asset, swap_data) = (Asset::mock_eth(), Asset::from_chain(Chain::SmartChain), SwapData::mock());
        let shown = |input_type: TransactionInputType| details(&testkit.confirmation(GemTransferData::mock(input_type), None).snapshot().view_state);

        assert!(
            shown(TransactionInputType::Swap {
                from_asset: from_asset.clone(),
                to_asset: to_asset.clone(),
                swap_data: swap_data.clone(),
            })
            .contains(&GemConfirmRowContent::Details {
                details: GemConfirmDetails::Swap {
                    details: swap_quote_details(swap_data.quote, from_asset.clone(), to_asset, None, None, Currency::USD),
                },
            }),
            "a swap shows its quote before the load prices it"
        );
        assert!(!shown(TransactionInputType::Transfer { asset: from_asset }).iter().any(|row| matches!(row, GemConfirmRowContent::Details { .. })));
    }

    #[test]
    fn test_view_state_names_the_recipient_from_the_shown_load() {
        let testkit = ConfirmTestkit::new(mock_tron_wallet());
        let confirmation = testkit.confirmation(mock_tron_transfer(0.into()), None);
        let named = current(&confirmation).loaded(ConfirmState::preloaded(GemConfirmLoad {
            address_name: Some(AddressName::mock(TEST_TRON_RECIPIENT, "Friend", AddressType::Address, VerificationStatus::Verified)),
            ..GemConfirmLoad::mock()
        }));
        let failed = named.refreshed().failed(GemConfirmError::Offline);

        let shown = recipient(&confirmation.view_state(&named));
        assert!(matches!(&shown, Some(GemLocalizedText::Text { text }) if text.starts_with("Friend (")), "{shown:?}");
        assert_eq!(recipient(&confirmation.view_state(&failed)), shown, "a failed reload keeps the name the screen already shows");
    }

    #[test]
    fn test_the_request_simulation_shows_before_the_load_without_waiting_for_its_assets() {
        block_on(async {
            let testkit = ConfirmTestkit::new(mock_tron_wallet());
            let warnings = vec![SimulationWarning::validation_error("careful")];
            let simulation = SimulationResult {
                warnings: warnings.clone(),
                balance_changes: vec![SimulationBalanceChange::mock(AssetId::from(Chain::Tron, Some("unknown-token".into())), BigInt::from(1), 6)],
                ..SimulationResult::default()
            };
            let confirmation = testkit.confirmation(mock_tron_transfer(0.into()), Some(simulation));

            assert_eq!(warning_rows(&warnings).len(), 1);
            assert!(confirmation.snapshot().view_state.sections.contains(&GemConfirmSection::Warnings { rows: warning_rows(&warnings) }));

            let preloaded = preload(&confirmation).await;
            assert_eq!(preloaded.simulation.warnings, warning_rows(&warnings));
            assert!(preloaded.simulation.simulation.is_none());
        });
    }

    #[test]
    fn test_a_payment_shows_what_its_own_transaction_changes() {
        block_on(async {
            let testkit = ConfirmTestkit::with_solana_node();
            let request: serde_json::Value = serde_json::from_str(include_str!("../../../../crates/gem_wallet_connect/testdata/solana_send_transaction.json")).unwrap();
            let extra = TransferDataExtra::mock_encoded_transaction(request["transaction"].as_str().unwrap().into());
            let transfer = GemTransferData::mock(TransactionInputType::mock_payment(Asset::mock_sol(), extra));
            let confirmation = testkit.confirmation(transfer, None);

            assert!(preload(&confirmation).await.simulation.simulation.is_none(), "the request brings no simulation");

            let loaded = load(&confirmation).await;
            assert_eq!(loaded.load().unwrap().simulation.simulation.as_ref().map(|simulation| simulation.balance_changes.len()), Some(1));
            assert!(confirmation.snapshot().view_state.sections.iter().any(|section| matches!(section, GemConfirmSection::BalanceChanges { .. })));
        });
    }

    #[test]
    fn test_only_the_shown_revision_can_be_sent() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.confirmation(mock_bitcoin_transfer(10_000.into()), None);
            load(&confirmation).await;
            let shown = confirmation.snapshot().revision;

            confirmation.change_fee(GemNetworkFeeChange::selection(GemConfirmFeeSelection::Priority { priority: FeePriority::Fast }));
            let changed = confirmation.snapshot().revision;

            assert_ne!(changed, shown);
            assert!(!confirmation.prepare_submit(shown), "a tap on the fee the screen no longer shows sends nothing");
            assert!(!confirmation.prepare_submit(changed), "the new fee is not loaded yet");
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Skipped), "nothing is signed without a started send");

            load(&confirmation).await;
            assert!(!confirmation.prepare_submit(shown));
            assert!(confirmation.prepare_submit(changed));
            assert!(!confirmation.prepare_submit(changed), "a second tap does not start a second send");
            assert!(confirmation.snapshot().is_sending);
        });
    }

    #[test]
    fn test_a_send_that_fails_shows_its_error_and_can_be_sent_again() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.confirmation(mock_bitcoin_transfer(10_000.into()), None);
            load(&confirmation).await;
            let revision = confirmation.snapshot().revision;

            assert!(confirmation.prepare_submit(revision));
            confirmation.cancel_submit();
            assert_eq!(confirmation.snapshot().action, Some(GemConfirmAction::Execute), "a cancelled authentication returns to the shown amounts");
            assert!(!confirmation.snapshot().is_sending);

            assert!(confirmation.prepare_submit(revision));
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Failed { .. }), "the test keystore cannot sign");
            let failed = confirmation.snapshot();

            assert_eq!(failed.action, Some(GemConfirmAction::Execute));
            assert!(!failed.is_sending);
            assert_eq!(failed.revision, revision);
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Skipped), "a finished send is not signed again without a new tap");
            assert!(confirmation.prepare_submit(revision), "the same amounts can be sent again");
        });
    }

    #[test]
    fn test_a_load_fits_the_stack_swift_polls_it_on() {
        let loaded = std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(|| {
                let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
                block_on(load(&testkit.confirmation(mock_bitcoin_transfer(10_000.into()), None))).action()
            })
            .unwrap()
            .join()
            .unwrap();

        assert_eq!(loaded, Some(GemConfirmAction::Execute));
    }

    #[test]
    fn test_a_driver_of_an_older_revision_loads_nothing() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.confirmation(mock_bitcoin_transfer(10_000.into()), None);
            let older = confirmation.snapshot().revision;

            confirmation.change_fee(GemNetworkFeeChange::selection(GemConfirmFeeSelection::Priority { priority: FeePriority::Fast }));
            confirmation.preload(older).await;
            confirmation.load(older).await;

            assert!(confirmation.session().is_loading(), "the newer revision still waits for its own answer");
            assert!(confirmation.session().load().is_none());
        });
    }

    #[test]
    fn test_a_payment_asset_that_needs_verification_is_quoted_by_the_preload() {
        block_on(async {
            let address = "0x92abCE21234D71EC443E679f3a1feAFD3Fc830fB";
            let wallet = Wallet::mock_with_accounts([Chain::Ethereum, Chain::Optimism].map(|chain| Account::mock(chain, address)).to_vec());
            let options = include_str!("../../../../crates/payment/testdata/wallet_connect_pay/options_identity_required.json");
            let provider = Arc::new(TestAlienProvider::with_json_by_path(200, &[("/options", options)]));
            let testkit = ConfirmTestkit::with_provider(wallet, provider.clone());
            let confirmation = testkit.confirmation(GemTransferData::mock_payment(Asset::mock_eth(), PaymentInvoice::mock()), None);
            let quotes = || provider.requested_paths().iter().filter(|path| path.contains("/options")).count();

            confirmation.preload(confirmation.snapshot().revision).await;
            assert_eq!(quotes(), 0, "a payment opens with the quote it came with");

            confirmation.select_payment_asset(AssetId::from_chain(Chain::Optimism));
            let revision = confirmation.snapshot().revision;
            confirmation.preload(revision).await;
            assert!(confirmation.session().is_loading());
            assert_eq!(confirmation.snapshot().transfer.input_asset().id, AssetId::from_chain(Chain::Optimism), "the picked asset shows before the load ends");

            confirmation.load(revision).await;
            assert!(!confirmation.session().is_loading());
            assert!(confirmation.snapshot().view_state.verification.is_some());
            assert_eq!(quotes(), 1);

            confirmation.refresh();
            assert_eq!(confirmation.snapshot().revision, revision, "the timer leaves the open form alone");
            confirmation.reload();
            confirmation.preload(confirmation.snapshot().revision).await;
            assert_eq!(quotes(), 2, "a verified payment is quoted again");
        });
    }

    #[test]
    fn test_a_request_names_what_it_approves_before_its_fee_is_known() {
        block_on(async {
            let usdt = Asset::mock_tron_usdt();
            let known = ConfirmTestkit::new(mock_tron_wallet());
            known.assets.assets.lock().unwrap().push(default_asset_basic(usdt.clone()));
            let unknown = ConfirmTestkit::new(mock_tron_wallet());
            let named = GemSimulationValue::new(usdt.clone(), GemApprovalValue::Unlimited).header;
            let placeholder = GemValueHeader::asset(asset_icon(&usdt.id), GemLocalizedText::Text { text: String::new() }, None);

            for (testkit, expected) in [(known, named), (unknown, placeholder)] {
                let confirmation = testkit.confirmation(mock_tron_dapp_transfer(), Some(mock_unlimited_approval_simulation(usdt.id.clone())));
                confirmation.preload(confirmation.snapshot().revision).await;

                assert_eq!(confirmation.snapshot().header.header, GemTransactionHeader::Value { header: expected });
            }
        });
    }
}
