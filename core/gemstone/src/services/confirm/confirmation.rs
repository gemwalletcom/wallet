use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use primitives::{AssetId, ChainAddress, PaymentLink, PaymentVerification, PerpetualType, SimulationResult, TransactionInputType, Wallet};

use super::error::GemConfirmErrorInfo;
use super::header;
use super::rules::preload_simulation;
use super::{
    ConfirmRequest, ConfirmSession, ConfirmState, ConfirmSwapQuote, GemConfirmDetails, GemConfirmError, GemConfirmFeeLoad, GemConfirmFeeRow, GemConfirmFeeSelection, GemConfirmInput, GemConfirmLoad, GemConfirmLoadOptions, GemConfirmRowLink,
    GemConfirmSnapshot, GemConfirmTransferService, GemConfirmViewState, GemSubmitOutcome, GemSubmitResult, SendInput, SendPlan,
};
use crate::models::list::GemListRow;
use crate::payment::GemPaymentLoad;
use crate::services::amount::model::GemNumberFormat;
use crate::services::perpetual::model::perpetual_confirm_details;
use crate::services::perpetual::rules::modify_row;
use crate::services::simulation::warning_rows;
use crate::services::swap::model::swap_quote_details;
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

    async fn load_payment(&self, request: ConfirmRequest, link: PaymentLink, asset_id: AssetId) {
        let transfer = match self.payment_transfer(&link, asset_id).await {
            Ok(transfer) => transfer,
            Err(error) => return self.session().on_load_failed(request.id, error),
        };
        let result = Box::pin(self.load_screen(transfer.clone(), None, None, &request)).await;
        let mut session = self.session();
        match result {
            Ok((request, state)) => session.on_loaded(request, *state),
            Err(error) => session.on_payment_failed(request.id, transfer, error),
        }
    }

    async fn load_screen(&self, transfer: GemTransferData, held: Option<GemConfirmLoad>, quote: Option<ConfirmSwapQuote>, request: &ConfirmRequest) -> Result<(ConfirmRequest, Box<ConfirmState>), GemConfirmError> {
        if transfer.verification().is_some() {
            return Box::pin(self.verification_screen(transfer, held, request)).await;
        }
        let now = Instant::now();
        let quote = quote.or_else(|| ConfirmSwapQuote::initial(&transfer, self.created_at));
        let (transfer, swap) = Box::pin(self.service.refreshed_swap(&self.wallet, transfer, quote, now)).await?;
        let input = self.service.confirm_input(self.wallet.clone(), transfer)?;
        let requested = async {
            match &self.simulation {
                Some(simulation) => Some(self.service.simulation_state(input.transfer.input_type.clone(), simulation.clone()).await),
                None => None,
            }
        };
        let (screen, fee, requested) = futures::join!(Box::pin(self.shown_load(input.transfer.clone(), held)), Box::pin(self.load_fee(&input, &request.options)), Box::pin(requested));
        let (screen, fee) = (screen?, fee?);
        let options = request.options.with_held_fee_asset(&fee.fee_asset.id, &screen.fee_assets);
        let fee = match options == request.options {
            true => fee,
            false => Box::pin(self.load_fee(&input, &options)).await?,
        };
        let (fee, swap) = match Box::pin(self.service.fitted_max_swap(&self.wallet, &fee, swap.clone(), now)).await? {
            Some((transfer, swap)) => (Box::pin(self.load_fee(&GemConfirmInput { transfer, ..input }, &options)).await?, swap),
            None => (fee, swap),
        };
        let requested = requested.transpose()?;
        let screen = GemConfirmLoad {
            transfer: fee.confirm_data.input.transfer.clone(),
            ..screen
        };
        Ok((ConfirmRequest { id: request.id, options }, Box::new(screen.with_fee(fee, requested, swap))))
    }

    async fn verification_screen(&self, transfer: GemTransferData, held: Option<GemConfirmLoad>, request: &ConfirmRequest) -> Result<(ConfirmRequest, Box<ConfirmState>), GemConfirmError> {
        Ok((request.clone(), Box::new(ConfirmState::preloaded(Box::pin(self.shown_load(transfer, held)).await?))))
    }

    async fn shown_load(&self, transfer: GemTransferData, held: Option<GemConfirmLoad>) -> Result<GemConfirmLoad, GemConfirmError> {
        match held {
            Some(load) => Ok(load),
            None => Box::pin(self.preload_transfer(transfer)).await,
        }
    }

    async fn preload_transfer(&self, transfer: GemTransferData) -> Result<GemConfirmLoad, GemConfirmError> {
        let input = self.service.confirm_input(self.wallet.clone(), transfer)?;
        self.service.state(self.wallet.id.clone(), &input, self.simulation.clone()).await
    }

    async fn payment_transfer(&self, link: &PaymentLink, asset_id: AssetId) -> Result<GemTransferData, GemConfirmError> {
        let addresses = self.wallet.accounts.iter().map(|account| ChainAddress::new(account.chain, account.address.clone())).collect();
        match self.service.payment().select_asset(link, addresses, asset_id).await? {
            GemPaymentLoad::Sign { transfer } => Ok(transfer),
            GemPaymentLoad::Verify { invoice, asset_id, url } => Ok(self.service.payment().quote_transfer_data(invoice, asset_id, PaymentVerification { url }).await?),
        }
    }

    fn error_info(&self, session: &ConfirmSession, error: GemConfirmError) -> Option<GemConfirmErrorInfo> {
        let transfer = &session.transfer;
        let (prices, fee_asset_id) = match session.load() {
            Some(load) => (load.metadata.prices.clone(), load.fee_asset.id.clone()),
            None => (Vec::new(), transfer.fee_asset().id),
        };
        super::error::confirm_error_info(error, prices, self.service.get_currency(), transfer.input_asset().id, fee_asset_id)
    }

    fn simulation_warnings(&self, load: Option<&GemConfirmLoad>) -> Vec<GemListRow> {
        match load {
            Some(load) => load.simulation.warnings.clone(),
            None => warning_rows(self.simulation.as_ref().map(|simulation| simulation.warnings.as_slice()).unwrap_or_default()),
        }
    }

    fn details(&self, transfer: &GemTransferData, load: Option<&GemConfirmLoad>) -> Option<GemConfirmDetails> {
        match &transfer.input_type {
            TransactionInputType::Swap { from_asset, to_asset, swap_data } => Some(GemConfirmDetails::Swap {
                details: swap_quote_details(
                    swap_data.quote.clone(),
                    from_asset.clone(),
                    to_asset.clone(),
                    load.and_then(|load| load.metadata.asset_price()).map(|price| price.price),
                    load.and_then(|load| load.metadata.price(to_asset.id.clone())).map(|price| price.price),
                    self.service.get_currency(),
                ),
            }),
            TransactionInputType::Perpetual {
                asset,
                perpetual_type: PerpetualType::Modify { data },
            } => modify_row(asset, data).map(|row| GemConfirmDetails::PerpetualModify { row }),
            TransactionInputType::Perpetual { asset, perpetual_type } => perpetual_confirm_details(asset.clone(), perpetual_type.clone()).map(|details| GemConfirmDetails::Perpetual { details }),
            TransactionInputType::Transfer { .. }
            | TransactionInputType::Deposit { .. }
            | TransactionInputType::Withdrawal { .. }
            | TransactionInputType::Stake { .. }
            | TransactionInputType::TokenApprove { .. }
            | TransactionInputType::Generic { .. }
            | TransactionInputType::Payment { .. }
            | TransactionInputType::TransferNft { .. }
            | TransactionInputType::Account { .. }
            | TransactionInputType::Earn { .. } => None,
        }
    }

    fn view_state(&self, session: &ConfirmSession) -> GemConfirmViewState {
        let load = session.load();
        let transfer = &session.transfer;
        let send_started = session.send_started();
        let rows = self.service.row_contents(
            transfer,
            self.wallet.clone(),
            load.and_then(|load| load.address_name.clone()),
            session.is_loading() || send_started,
            self.details(transfer, load),
        );
        let load_error = session.load_error().cloned();
        let error_info = load_error.clone().and_then(|error| self.error_info(session, error));
        let verification = transfer.verification();
        GemConfirmViewState {
            button: session.button().authenticated(self.authentication),
            fee_row: GemConfirmFeeRow::new(
                session.fee_value(),
                load.map(|load| load.fee_asset.clone()).unwrap_or_else(|| transfer.fee_asset()),
                GemConfirmRowLink::new(load.is_some_and(|load| load.fee.is_some() || load.shows_fee_assets())).closed(send_started),
            ),
            title: transfer.title(),
            sheet: error_info.clone().filter(|_| session.sheet().is_some()),
            sections: super::rules::confirm_sections(
                rows,
                transfer.payment_message(),
                self.simulation_warnings(load),
                load.and_then(|load| load.simulation.simulation.clone()),
                verification.is_some(),
                load_error,
                error_info,
            ),
            verification,
        }
    }

    async fn send(&self, plan: SendPlan) -> Result<GemSubmitResult, GemConfirmError> {
        let input = SendInput {
            wallet: self.wallet.clone(),
            simulation: self.simulation.clone().or_else(|| plan.confirm_data.simulation.clone()),
            confirm: plan.confirm_data,
            value: plan.amount.value,
            network_fee: plan.amount.network_fee,
            swap_quote: plan.swap_quote,
        };
        Box::pin(self.service.submit(input)).await
    }

    async fn load_fee(&self, input: &GemConfirmInput, options: &GemConfirmLoadOptions) -> Result<GemConfirmFeeLoad, GemConfirmError> {
        let input_type = &input.transfer.input_type;
        let fee = match Box::pin(self.service.confirm().load(&self.wallet.id, input, options, self.service.get_currency())).await {
            Ok(fee) => fee,
            Err(error) => return Err(Box::pin(self.service.insufficient_funds(self.wallet.id.clone(), &input.transfer)).await.unwrap_or(error)),
        };
        let simulation = match preload_simulation(self.simulation.as_ref(), &fee.confirm_data) {
            Some(simulation) => Some(Box::pin(self.service.simulation_state(input_type.clone(), simulation)).await?),
            None => None,
        };
        Ok(GemConfirmFeeLoad { simulation, ..fee })
    }
}

#[uniffi::export]
impl GemConfirmation {
    pub fn snapshot(&self) -> GemConfirmSnapshot {
        let session = self.session();
        GemConfirmSnapshot {
            revision: session.request.id,
            phase: session.phase(),
            transfer: session.transfer.clone(),
            action: session.action(),
            header: header::header(&session, self.simulation.as_ref(), self.service.get_currency()),
            view_state: self.view_state(&session),
            network_fee: session.state.as_ref().map(|state| state.network_fee_screen(self.service.get_currency(), self.format.clone())),
        }
    }

    pub fn reload(&self) {
        self.session().on_reload();
    }

    pub fn refresh(&self) {
        self.session().on_refresh();
    }

    pub fn select_fee(&self, selection: GemConfirmFeeSelection) {
        self.session().on_fee_selection(selection);
    }

    pub fn select_fee_asset(&self, asset_id: AssetId) {
        self.session().on_fee_asset(asset_id);
    }

    pub fn select_payment_asset(&self, asset_id: AssetId) {
        self.session().on_payment_asset(asset_id);
    }

    pub fn sheet_shown(&self, revision: u64) {
        self.session().on_sheet_shown(revision);
    }

    pub async fn preload(&self, revision: u64) {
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
        let (request, transfer, held, quote, pick) = {
            let session = self.session();
            let Some(request) = session.loading(revision) else {
                return;
            };
            let state = session.state.as_ref();
            (
                request.clone(),
                session.transfer.clone(),
                state.map(|state| state.load.clone()),
                state.and_then(|state| state.prepared.as_ref()).and_then(|prepared| prepared.swap.clone()),
                session.payment_pick(),
            )
        };
        if let Some((link, asset_id)) = pick {
            return Box::pin(self.load_payment(request, link, asset_id)).await;
        }
        let result = Box::pin(self.load_screen(transfer, held, quote, &request)).await;
        let mut session = self.session();
        match result {
            Ok((request, state)) => session.on_loaded(request, *state),
            Err(error) => session.on_load_failed(request.id, error),
        }
    }

    pub fn start_send(&self, revision: u64) -> bool {
        self.session().on_send_started(revision)
    }

    pub fn cancel_send(&self) {
        self.session().on_send_cancelled();
    }

    pub async fn submit(&self) -> GemSubmitOutcome {
        let Some(plan) = self.session().on_submit() else {
            return GemSubmitOutcome::Skipped;
        };
        let result = Box::pin(self.send(plan)).await;
        self.session().on_submitted(result)
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use num_bigint::BigInt;
    use primitives::{Account, Asset, AssetId, Chain, FeePriority, PaymentInvoice, PaymentQuote, SimulationBalanceChange, SimulationResult, SimulationWarning, TransactionInputType, TransferDataExtra, Wallet, WalletId};

    use std::sync::atomic::{AtomicUsize, Ordering};

    use primitives::{AddressName, AddressType, VerificationStatus};

    fn current(confirmation: &GemConfirmation) -> ConfirmSession {
        confirmation.session().clone()
    }

    fn format() -> GemNumberFormat {
        GemNumberFormat { decimal_separator: ".".to_string() }
    }

    async fn loaded(confirmation: &GemConfirmation, session: ConfirmSession) -> ConfirmSession {
        let revision = session.request.id;
        *confirmation.session() = session;
        confirmation.load(revision).await;
        current(confirmation)
    }

    async fn load(confirmation: &GemConfirmation, session: &ConfirmSession) -> Result<GemConfirmLoad, GemConfirmError> {
        let loaded = loaded(confirmation, session.clone()).await;
        match &loaded.phase {
            ConfirmPhase::Failed { error } => Err(error.clone()),
            ConfirmPhase::Loading | ConfirmPhase::Ready { .. } | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => Ok(loaded.load().cloned().unwrap()),
        }
    }

    async fn preloaded(confirmation: &GemConfirmation) -> GemConfirmLoad {
        confirmation.preload(confirmation.snapshot().revision).await;
        let session = current(confirmation);
        match &session.phase {
            ConfirmPhase::Failed { error } => panic!("preload failed: {error}"),
            ConfirmPhase::Loading | ConfirmPhase::Ready { .. } | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => session.load().cloned().unwrap(),
        }
    }

    use super::super::ConfirmState;
    use super::super::error::{GemConfirmErrorDisplay, GemConfirmErrorSheet};
    use super::super::model::{ConfirmPhase, ConfirmSession, GemConfirmAction, GemConfirmFeeValue, GemConfirmPhase, GemConfirmRowLink, GemFeeRateKind, GemSubmitOutcome};
    use super::super::testkit::{
        ConfirmSteps, ConfirmTestkit, TEST_TRON_RECIPIENT, mock_bitcoin_transfer, mock_bitcoin_wallet, mock_tempo_node, mock_tron_dapp_transfer, mock_tron_transfer, mock_tron_wallet, mock_unlimited_approval_simulation,
    };
    use super::GemConfirmation;
    use crate::models::button::GemButtonState;
    use crate::models::placeholder::EMPTY_VALUE;
    use crate::services::amount::model::GemNumberFormat;
    use crate::services::assets::icon::asset_icon;
    use crate::services::assets::model::GemValueHeader;
    use crate::services::assets::rules::default_asset_basic;
    use crate::services::balance::GemAssetBalance;
    use crate::services::balance::GemBalanceRequirement;
    use crate::services::confirm::model::{GemApprovalValue, GemSimulationValue};
    use crate::services::confirm::{GemConfirmDetails, GemConfirmError, GemConfirmFeeSelection, GemConfirmLoad, GemConfirmRowContent, GemConfirmSection, GemConfirmViewState};
    use crate::services::localization::GemLocalizedText;
    use crate::services::simulation::warning_rows;
    use crate::services::swap::model::swap_quote_details;
    use crate::services::transactions::model::GemTransactionHeader;
    use crate::services::transfer::GemRecipient;
    use crate::services::transfer::GemTransferData;
    use crate::testkit::TestAlienProvider;
    use primitives::currency::Currency;
    use primitives::known_assets::{TEMPO_PATHUSD, TEMPO_USDT0};
    use primitives::testkit::signer_mock::{TEST_EVM_RECIPIENT, TEST_EVM_SENDER};
    use std::sync::Arc;

    #[test]
    fn test_request_wallet_balances_ignore_selected_wallet() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let selected_wallet = Wallet {
                id: WalletId::Multicoin("other-wallet".into()),
                ..Wallet::mock()
            };
            let testkit = ConfirmTestkit::new(wallet.clone(), selected_wallet);
            let transfer = mock_tron_transfer(0.into());
            let confirmation = testkit.service.confirmation(wallet.clone(), transfer, None, format());

            let state = preloaded(&confirmation).await;

            assert_eq!(state.sender.address, wallet.accounts[0].address);
            assert_eq!(state.sender.chain, Chain::Tron);
            assert_eq!(state.metadata.asset_balance.available, 100u32.into());
            assert_eq!(state.metadata.fee_asset_balance.available, 100u32.into());
            assert_eq!(*testkit.balances.requests.lock().unwrap(), vec![wallet.id.clone()]);

            assert!(load(&confirmation, &current(&confirmation)).await.is_err());
            assert_eq!(*testkit.balances.requests.lock().unwrap(), vec![wallet.id.clone(), wallet.id]);
            assert!(testkit.balances.balance_writes.lock().unwrap().is_empty(), "confirming reads balances and never writes them");
            assert!(testkit.balances.enable_writes.lock().unwrap().is_empty());
        });
    }

    #[test]
    fn test_view_state_reads_one_screen() {
        let wallet = mock_tron_wallet();
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let transfer = mock_tron_transfer(10.into());
        let confirmation = testkit.service.confirmation(wallet, transfer, None, format());
        let session = current(&confirmation);

        let state = confirmation.view_state(&session.clone());

        assert_eq!(state.button, session.button().authenticated(confirmation.authentication));
        assert_eq!(state.fee_row, super::super::GemConfirmFeeRow::new(session.fee_value(), current(&confirmation).transfer.fee_asset(), GemConfirmRowLink::None));
        assert_eq!(confirmation.snapshot().network_fee, None, "nothing loaded, no fee screen");
        assert_eq!(details(&state), confirmation.service.row_contents(&session.transfer, confirmation.wallet.clone(), None, true, None));
        assert_eq!(state.title, current(&confirmation).transfer.title());
        assert_eq!(state.verification, None);
    }

    #[test]
    fn test_view_state_carries_the_sheet_a_load_failure_presents() {
        let wallet = mock_tron_wallet();
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let confirmation = testkit.service.confirmation(wallet, mock_tron_transfer(10.into()), None, format());
        let failed = |error: GemConfirmError| current(&confirmation).with(|session| session.on_load_failed(session.request.id, error));

        let state = confirmation.view_state(&failed(GemConfirmError::ScanMalicious));

        assert_eq!(state.sections.last(), Some(&GemConfirmSection::NetworkFee), "the suspicious-address notice replaces the error row");
        assert_eq!(state.sheet.map(|info| info.sheet), Some(GemConfirmErrorSheet::Malicious));
        assert_eq!(confirmation.view_state(&failed(GemConfirmError::Offline)).sheet, None, "an error without a sheet stays in its row");
    }

    #[test]
    fn test_a_bitcoin_send_without_utxos_keeps_the_fee_options_above_its_balance_error() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(129_576, &[]);
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None, format());

            let session = loaded(&confirmation, current(&confirmation)).await;
            let fee = session.load().and_then(|load| load.fee.clone()).unwrap().value;
            let state = confirmation.view_state(&session.clone());
            let rates = confirmation.snapshot().network_fee.and_then(|screen| screen.rates).unwrap();

            assert!(matches!(session.phase, ConfirmPhase::Ready { .. }));
            assert_eq!(session.button().state, GemButtonState::Disabled);
            assert_eq!(state.fee_row.link, GemConfirmRowLink::Enabled);
            assert_eq!(
                rates.rows.into_iter().map(|row| row.kind).collect::<Vec<_>>(),
                vec![GemFeeRateKind::Priority { priority: FeePriority::Normal }, GemFeeRateKind::Priority { priority: FeePriority::Fast }, GemFeeRateKind::Custom,],
            );
            let Some(GemConfirmSection::Error { error, info }) = state.sections.last() else {
                panic!("expected the balance error row last");
            };
            assert_eq!(
                error,
                &GemConfirmError::InsufficientBalance {
                    asset: Asset::mock_btc(),
                    requirement: GemBalanceRequirement::new(BigInt::from(10_000) + fee, 0u64.into()),
                },
            );
            assert!(info.is_some(), "the row opens the same sheet the load offers");
        });
    }

    fn tempo_confirmation(pathusd: GemAssetBalance, fee_loads: Arc<AtomicUsize>) -> (ConfirmTestkit, Arc<GemConfirmation>) {
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Tempo, TEST_EVM_SENDER)]);
        let testkit = ConfirmTestkit::with_provider(wallet.clone(), wallet.clone(), Arc::new(TestAlienProvider::with_jsonrpc(mock_tempo_node(fee_loads))));
        testkit.assets.assets.lock().unwrap().extend([TEMPO_PATHUSD.clone(), TEMPO_USDT0.clone()].map(default_asset_basic));
        testkit.balances.balances.lock().unwrap().insert(
            wallet.id.clone(),
            vec![
                GemAssetBalance {
                    asset_id: TEMPO_USDT0.id.clone(),
                    ..GemAssetBalance::mock_with_available(5_000_000)
                },
                pathusd,
            ],
        );
        let transfer = GemTransferData {
            recipient: GemRecipient::address(TEST_EVM_RECIPIENT.into()),
            value: BigInt::from(1_000_000),
            ..GemTransferData::mock(TransactionInputType::Transfer { asset: TEMPO_USDT0.clone() })
        };
        let confirmation = testkit.service.clone().confirmation(wallet, transfer, None, format());
        (testkit, confirmation)
    }

    #[test]
    fn test_a_reload_starts_from_the_held_fee_asset() {
        block_on(async {
            let fee_loads = Arc::new(AtomicUsize::new(0));
            let (_testkit, confirmation) = tempo_confirmation(GemAssetBalance::zero(TEMPO_PATHUSD.id.clone()), fee_loads.clone());

            let ready = loaded(&confirmation, current(&confirmation)).await;
            assert_eq!(ready.load().map(|load| load.fee_asset.clone()), Some(TEMPO_USDT0.clone()));
            assert_eq!(fee_loads.load(Ordering::SeqCst), 2, "the default fee token is not held, so the fee is loaded again with a held one");

            loaded(&confirmation, ready.refreshed()).await;
            assert_eq!(fee_loads.load(Ordering::SeqCst), 3, "a reload starts from the held fee token");
        });
    }

    #[test]
    fn test_picking_the_loaded_fee_asset_is_not_a_change() {
        block_on(async {
            let pathusd = GemAssetBalance {
                asset_id: TEMPO_PATHUSD.id.clone(),
                ..GemAssetBalance::mock_with_available(5_000_000)
            };
            let (_testkit, confirmation) = tempo_confirmation(pathusd, Arc::new(AtomicUsize::new(0)));

            let ready = loaded(&confirmation, current(&confirmation)).await;
            assert_eq!(ready.load().map(|load| load.fee_asset.clone()), Some(TEMPO_PATHUSD.clone()));
            assert_eq!(ready.fee_asset(TEMPO_PATHUSD.id.clone()).request, ready.request, "the fee token already loaded is not a change");
            let picked = ready.fee_asset(TEMPO_USDT0.id.clone());
            assert_ne!(picked.request, ready.request);
            assert_eq!(picked.fee_asset(TEMPO_USDT0.id.clone()).request, picked.request, "picking it again before the reload is not a change");
        });
    }

    #[test]
    fn test_a_fee_that_fails_the_load_can_be_changed_back() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(2_000, &[2_000]);
            let transfer = GemTransferData {
                use_max_amount: true,
                ..mock_bitcoin_transfer(2_000.into())
            };
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), transfer, None, format());
            let normal = GemConfirmFeeSelection::Priority {
                priority: current(&confirmation).transfer.default_fee_priority(),
            };

            let ready = loaded(&confirmation, current(&confirmation)).await;
            let custom = ready.with(|session| {
                session.on_fee_selection(GemConfirmFeeSelection::Custom {
                    base_fee: None,
                    rate: Some(BigInt::from(170)),
                })
            });
            let failed = loaded(&confirmation, custom).await;
            let ConfirmPhase::Failed { error } = &failed.phase else {
                panic!("expected the custom fee to fail the load");
            };
            assert_eq!(error.display(), GemConfirmErrorDisplay::DustThreshold { chain: Chain::Bitcoin });
            let state = confirmation.view_state(&failed.clone());

            assert_eq!(state.fee_row.value, GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() });
            assert_eq!(state.fee_row.link, GemConfirmRowLink::Enabled, "the fee that failed is the one the user has to change");
            assert!(confirmation.snapshot().network_fee.and_then(|screen| screen.rates).is_some());

            assert_eq!(loaded(&confirmation, failed.with(|session| session.on_fee_selection(normal))).await.action(), Some(GemConfirmAction::Execute));
        });
    }

    #[test]
    fn test_a_failed_first_load_has_no_fee_options_to_open() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let confirmation = testkit.service.confirmation(wallet, mock_tron_transfer(10.into()), None, format());

            let failed = loaded(&confirmation, current(&confirmation)).await;
            let state = confirmation.view_state(&failed.clone());

            assert!(matches!(failed.phase, ConfirmPhase::Failed { .. }));
            assert_eq!(state.fee_row.link, GemConfirmRowLink::None);
        });
    }

    #[test]
    fn test_a_sending_screen_keeps_the_fee_row_closed() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None, format());
            let ready = loaded(&confirmation, current(&confirmation)).await;
            let sending = ready.tapped();

            assert_eq!(confirmation.view_state(&ready).fee_row.link, GemConfirmRowLink::Enabled);
            assert_eq!(
                confirmation.view_state(&sending.clone()).fee_row.link,
                GemConfirmRowLink::Disabled,
                "a new fee would reload the screen under the transaction being sent"
            );
            assert_eq!(confirmation.view_state(&sending.submitted().send_result(Err(GemConfirmError::Offline))).fee_row.link, GemConfirmRowLink::Enabled);
        });
    }

    #[test]
    fn test_a_sending_screen_keeps_the_payment_asset_closed() {
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Ethereum, "0x0000000000000000000000000000000000000001")]);
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let invoice = PaymentInvoice {
            quotes: vec![PaymentQuote::mock(AssetId::from_chain(Chain::Ethereum)), PaymentQuote::mock(AssetId::from_chain(Chain::SmartChain))],
            ..PaymentInvoice::mock()
        };
        let transfer = GemTransferData::mock(TransactionInputType::Payment {
            asset: Asset::mock_eth(),
            invoice,
            extra: TransferDataExtra::mock(),
        });
        let confirmation = testkit.service.confirmation(wallet, transfer, None, format());
        let link = |session: ConfirmSession| {
            details(&confirmation.view_state(&session)).into_iter().find_map(|row| match row {
                GemConfirmRowContent::PaymentAsset { link, .. } => Some(link),
                _ => None,
            })
        };
        let ready = ConfirmSession {
            phase: ConfirmPhase::Ready { send_error: None },
            state: Some(ConfirmState::mock(GemConfirmLoad::mock_with_fee())),
            ..current(&confirmation)
        };
        let sending = ready.tapped();

        assert_eq!(link(current(&confirmation)), Some(GemConfirmRowLink::Disabled), "the row keeps its arrow while the screen loads");
        assert_eq!(link(ready), Some(GemConfirmRowLink::Enabled));
        assert_eq!(link(sending.clone()), Some(GemConfirmRowLink::Disabled), "another asset would reload the screen under the payment being sent");
        assert_eq!(link(sending.submitted().send_result(Err(GemConfirmError::Offline))), Some(GemConfirmRowLink::Enabled));
    }

    #[test]
    fn test_view_state_reads_the_authentication_once_per_screen() {
        let wallet = mock_tron_wallet();
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let transfer = mock_tron_transfer(10.into());
        let confirmation = testkit.service.confirmation(wallet, transfer, None, format());
        let session = current(&confirmation);

        for _ in 0..3 {
            confirmation.view_state(&session.clone());
        }

        assert_eq!(testkit.passwords.authentication_reads.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_view_state_picks_the_details_block_by_input_type() {
        let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Ethereum, "0xsender")]);
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let (from_asset, to_asset) = (Asset::mock_eth(), Asset::from_chain(Chain::SmartChain));
        let swap_data = primitives::SwapData::mock();
        let swap = GemTransferData::mock(TransactionInputType::Swap {
            from_asset: from_asset.clone(),
            to_asset: to_asset.clone(),
            swap_data: swap_data.clone(),
        });
        let confirmation = testkit.service.clone().confirmation(wallet.clone(), swap, None, format());

        assert!(
            details(&confirmation.view_state(&current(&confirmation))).contains(&GemConfirmRowContent::Details {
                details: GemConfirmDetails::Swap {
                    details: swap_quote_details(swap_data.quote, from_asset, to_asset, None, None, Currency::USD),
                },
            }),
            "a swap shows its quote before the load prices it"
        );

        let transfer = testkit.service.confirmation(wallet, GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_eth() }), None, format());
        let shown = transfer.view_state(&transfer.session());
        assert!(!details(&shown).iter().any(|row| matches!(row, GemConfirmRowContent::Details { .. })));
    }

    #[test]
    fn test_view_state_names_the_recipient_from_the_shown_load() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let confirmation = testkit.service.confirmation(wallet, mock_tron_transfer(0.into()), None, format());
            let name = AddressName::mock(TEST_TRON_RECIPIENT, "Friend", AddressType::Address, VerificationStatus::Verified);
            let session = current(&confirmation);
            let shown = ConfirmState::preloaded(GemConfirmLoad {
                address_name: Some(name.clone()),
                ..preloaded(&confirmation).await
            });
            let named = session.with(|session| session.on_loaded(session.request.clone(), shown));
            let names = confirmation.service.row_contents(&named.transfer, confirmation.wallet.clone(), Some(name), false, None);

            assert_eq!(details(&confirmation.view_state(&named.clone())), names);

            let failed = named.refreshed().with(|session| session.on_load_failed(session.request.id, GemConfirmError::Offline));
            assert_eq!(details(&confirmation.view_state(&failed)), names, "a failed reload keeps the name the screen already shows");
        });
    }

    #[test]
    fn test_the_request_warnings_show_before_the_load() {
        let wallet = mock_tron_wallet();
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let transfer = mock_tron_transfer(10.into());
        let warnings = vec![SimulationWarning::validation_error("careful")];
        let simulation = SimulationResult {
            warnings: warnings.clone(),
            ..SimulationResult::default()
        };
        let confirmation = testkit.service.confirmation(wallet, transfer, Some(simulation), format());

        let state = confirmation.view_state(&current(&confirmation));

        assert!(!warning_rows(&warnings).is_empty());
        assert!(state.sections.contains(&GemConfirmSection::Warnings { rows: warning_rows(&warnings) }));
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

    #[test]
    fn test_only_the_shown_revision_can_be_sent() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None, format());
            confirmation.load(confirmation.snapshot().revision).await;
            let shown = confirmation.snapshot().revision;

            confirmation.select_fee(GemConfirmFeeSelection::Priority { priority: FeePriority::Fast });
            let changed = confirmation.snapshot().revision;

            assert_ne!(changed, shown);
            assert!(!confirmation.start_send(shown), "a tap on the fee the screen no longer shows sends nothing");
            assert!(!confirmation.start_send(changed), "the new fee is not loaded yet");
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Skipped), "nothing is signed without a started send");

            confirmation.load(confirmation.snapshot().revision).await;
            assert!(!confirmation.start_send(shown));
            assert!(confirmation.start_send(changed));
            assert!(!confirmation.start_send(changed), "a second tap does not start a second send");
            assert_eq!(confirmation.snapshot().phase, GemConfirmPhase::Sending);
        });
    }

    #[test]
    fn test_a_send_that_fails_shows_its_error_and_can_be_sent_again() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None, format());
            confirmation.load(confirmation.snapshot().revision).await;
            let revision = confirmation.snapshot().revision;

            assert!(confirmation.start_send(revision));
            confirmation.cancel_send();
            assert_eq!(confirmation.snapshot().phase, GemConfirmPhase::Ready, "a cancelled authentication returns to the shown plan");

            assert!(confirmation.start_send(revision));
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Failed { .. }), "the test keystore cannot sign");
            let failed = confirmation.snapshot();

            assert_eq!(failed.phase, GemConfirmPhase::Ready);
            assert_eq!(failed.revision, revision);
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Skipped), "a finished send is not signed again without a new tap");
            assert!(confirmation.start_send(revision), "the same plan can be sent again");
        });
    }

    #[test]
    fn test_a_failed_newer_load_leaves_nothing_to_send() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(2_000, &[2_000]);
            let transfer = GemTransferData {
                use_max_amount: true,
                ..mock_bitcoin_transfer(2_000.into())
            };
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), transfer, None, format());
            confirmation.load(confirmation.snapshot().revision).await;
            let shown = confirmation.snapshot().revision;

            confirmation.select_fee(GemConfirmFeeSelection::Custom {
                base_fee: None,
                rate: Some(BigInt::from(170)),
            });
            confirmation.load(confirmation.snapshot().revision).await;
            let failed = confirmation.snapshot();

            assert_eq!(failed.action, Some(GemConfirmAction::Load));
            assert!(!confirmation.start_send(shown), "the plan shown before the failed change is not signed");
            assert!(!confirmation.start_send(failed.revision));
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Skipped));
        });
    }

    #[test]
    fn test_a_load_fits_the_stack_swift_polls_it_on() {
        let loaded = std::thread::Builder::new()
            .stack_size(512 * 1024)
            .spawn(|| {
                block_on(async {
                    let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
                    let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None, format());
                    let revision = confirmation.snapshot().revision;
                    confirmation.preload(revision).await;
                    confirmation.load(revision).await;
                    confirmation.snapshot().phase
                })
            })
            .unwrap()
            .join()
            .unwrap();

        assert_eq!(loaded, GemConfirmPhase::Ready);
    }

    #[test]
    fn test_an_answer_to_an_older_revision_is_dropped() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None, format());
            let older = current(&confirmation);
            let (request, state) = confirmation.load_screen(older.transfer.clone(), None, None, &older.request).await.unwrap();

            confirmation.select_fee(GemConfirmFeeSelection::Priority { priority: FeePriority::Fast });
            let newer = confirmation.snapshot().revision;
            confirmation.session().on_loaded(request, *state);
            confirmation.preload(older.request.id).await;
            confirmation.load(older.request.id).await;

            assert_eq!(confirmation.snapshot().revision, newer);
            assert_eq!(confirmation.snapshot().phase, GemConfirmPhase::Loading, "the newer revision still waits for its own answer");
            assert!(confirmation.session().load().is_none(), "a driver of the older revision starts no load for the newer one");
            assert!(!confirmation.start_send(older.request.id));
        });
    }

    #[test]
    fn test_execute_refuses_a_confirmation_without_a_load() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let transfer = mock_tron_transfer(0.into());
            let confirmation = testkit.service.confirmation(wallet, transfer, None, format());
            let revision = confirmation.snapshot().revision;

            assert!(!confirmation.start_send(revision));
            assert!(matches!(confirmation.submit().await, GemSubmitOutcome::Skipped));
            preloaded(&confirmation).await;
            assert!(!confirmation.start_send(revision), "a preload alone is not a plan to sign");
        });
    }

    #[test]
    fn test_state_shows_the_request_simulation_without_waiting_for_its_assets_and_names() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let simulation = SimulationResult {
                warnings: vec![SimulationWarning::validation_error("careful")],
                balance_changes: vec![SimulationBalanceChange::mock(AssetId::from(Chain::Tron, Some("unknown-token".into())), BigInt::from(1), 6)],
                ..SimulationResult::default()
            };
            let transfer = mock_tron_transfer(0.into());
            let confirmation = testkit.service.confirmation(wallet, transfer, Some(simulation.clone()), format());

            let state = preloaded(&confirmation).await;

            assert_eq!(state.simulation.warnings.len(), 1);
            assert!(state.simulation.simulation.is_none());
        });
    }

    #[test]
    fn test_load_payment_asset() {
        block_on(async {
            let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Ethereum, "0x0000000000000000000000000000000000000001")]);
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let confirmation = |input_type| testkit.service.clone().confirmation(wallet.clone(), GemTransferData::mock(input_type), None, format());
            let ethereum = Asset::from_chain(Chain::Ethereum);
            let sent = confirmation(TransactionInputType::Transfer { asset: ethereum.clone() });
            let paid = confirmation(TransactionInputType::mock_payment(ethereum.clone(), TransferDataExtra::mock()));

            assert_eq!(current(&sent).paid_with(AssetId::from_chain(Chain::SmartChain)).request, current(&sent).request, "a transfer has no payment asset to pick");
            let session = current(&paid);
            assert_eq!(session.paid_with(ethereum.id).request, session.request, "the asset already paid with is not loaded again");
        });
    }

    #[test]
    fn test_a_request_names_what_it_approves_before_its_fee_is_known() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let usdt = Asset::mock_tron_usdt();
            let known = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            known.assets.assets.lock().unwrap().push(default_asset_basic(usdt.clone()));
            let unknown = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let named = GemSimulationValue::new(usdt.clone(), GemApprovalValue::Unlimited).header;
            let placeholder = GemValueHeader::asset(asset_icon(&usdt.id), GemLocalizedText::Text { text: String::new() }, None);

            for (testkit, expected) in [(known, named), (unknown, placeholder)] {
                let confirmation = testkit
                    .service
                    .clone()
                    .confirmation(wallet.clone(), mock_tron_dapp_transfer(), Some(mock_unlimited_approval_simulation(usdt.id.clone())), format());
                confirmation.preload(confirmation.snapshot().revision).await;

                assert_eq!(confirmation.snapshot().header.header, GemTransactionHeader::Value { header: expected });
            }
        });
    }
}
