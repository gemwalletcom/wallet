use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use primitives::{AddressName, AssetId, ChainAddress, PaymentVerification, PerpetualType, SimulationResult, TransactionInputType, Wallet};

use super::error::GemConfirmErrorInfo;
use super::header::{self, GemConfirmHeader};
use super::rules::{asset_pick_needs_reload, preload_simulation};
use super::{
    ConfirmState, ConfirmSwapQuote, GemConfirmDetails, GemConfirmError, GemConfirmFeeLoad, GemConfirmFeeRow, GemConfirmInput, GemConfirmLoad, GemConfirmLoadOptions, GemConfirmRowContent, GemConfirmRowLink,
    GemConfirmScreen, GemConfirmStage, GemConfirmTransferService, GemConfirmViewState, GemNetworkFeeChange, GemNetworkFeeScreen, GemSubmitResult, GemTransferAmountResult, SendInput,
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
    transfer: Mutex<GemTransferData>,
    options: Mutex<GemConfirmLoadOptions>,
    simulation: Option<SimulationResult>,
    state: Mutex<Option<ConfirmState>>,
    latest_load: AtomicU64,
    created_at: Instant,
    authentication: GemKeystoreAuthentication,
}

impl GemConfirmation {
    pub(super) fn new(service: Arc<GemConfirmTransferService>, wallet: Wallet, transfer: GemTransferData, simulation: Option<SimulationResult>) -> Self {
        Self {
            authentication: service.authentication(),
            service,
            wallet,
            options: Mutex::new(GemConfirmLoadOptions::initial(&transfer)),
            transfer: Mutex::new(transfer),
            simulation,
            state: Mutex::new(None),
            latest_load: AtomicU64::new(0),
            created_at: Instant::now(),
        }
    }

    fn stored(&self) -> MutexGuard<'_, Option<ConfirmState>> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn options(&self) -> MutexGuard<'_, GemConfirmLoadOptions> {
        self.options.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn update_options(&self, update: impl FnOnce(&GemConfirmLoadOptions) -> GemConfirmLoadOptions) -> bool {
        let mut options = self.options();
        let updated = update(&options);
        let changed = updated != *options;
        *options = updated;
        changed
    }

    fn store_latest(&self, load: u64, result: Result<ConfirmState, GemConfirmError>) -> Result<GemConfirmLoad, GemConfirmError> {
        let mut stored = self.stored();
        if self.latest_load.load(Ordering::SeqCst) != load {
            return Err(GemConfirmError::Cancelled);
        }
        let state = result?;
        let loaded = state.load.clone();
        *self.transfer.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = loaded.transfer.clone();
        *stored = Some(state);
        Ok(loaded)
    }

    async fn load_screen(&self, options: &GemConfirmLoadOptions) -> Result<ConfirmState, GemConfirmError> {
        let now = Instant::now();
        let transfer = self.transfer();
        let held = self.stored().as_ref().and_then(|state| state.swap.clone()).or_else(|| ConfirmSwapQuote::initial(&transfer, self.created_at));
        let (transfer, swap) = Box::pin(self.service.refreshed_swap(&self.wallet, transfer, held, now)).await?;
        let input = self.service.confirm_input(self.wallet.clone(), transfer)?;
        let requested = async {
            match &self.simulation {
                Some(simulation) => Some(self.service.simulation_state(input.transfer.input_type.clone(), simulation.clone()).await),
                None => None,
            }
        };
        let (screen, fee, requested) = futures::join!(Box::pin(self.state()), Box::pin(self.load_fee(&input, options)), Box::pin(requested));
        let (screen, fee) = (screen?, fee?);
        let held = options.with_held_fee_asset(&fee.fee_asset.id, &screen.fee_assets);
        let fee = match held == *options {
            true => fee,
            false => {
                self.update_options(|current| current.with_held_fee_asset(&fee.fee_asset.id, &screen.fee_assets));
                Box::pin(self.load_fee(&input, &held)).await?
            }
        };
        let (fee, swap) = match Box::pin(self.service.fitted_max_swap(&self.wallet, &fee, swap.clone(), now)).await? {
            Some((transfer, swap)) => (Box::pin(self.load_fee(&GemConfirmInput { transfer, ..input }, &held)).await?, swap),
            None => (fee, swap),
        };
        let requested = requested.transpose()?;
        let screen = GemConfirmLoad {
            transfer: fee.confirm_data.input.transfer.clone(),
            ..screen
        };
        Ok(screen.with_fee(fee, requested, swap))
    }

    fn row_contents(&self, address_name: Option<AddressName>) -> Vec<GemConfirmRowContent> {
        self.service.row_contents(self.transfer(), self.wallet.clone(), address_name)
    }

    fn simulation_warnings(&self, state: Option<&ConfirmState>) -> Vec<GemListRow> {
        match state {
            Some(state) => state.load.simulation.warnings.clone(),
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
            _ => None,
        }
    }

    async fn load_fee(&self, input: &GemConfirmInput, options: &GemConfirmLoadOptions) -> Result<GemConfirmFeeLoad, GemConfirmError> {
        let input_type = &input.transfer.input_type;
        let fee = match self.service.confirm().load(&self.wallet.id, input, options, self.service.get_currency()).await {
            Ok(fee) => fee,
            Err(error) => return Err(self.service.insufficient_funds(self.wallet.id.clone(), &input.transfer).await.unwrap_or(error)),
        };
        let simulation = match preload_simulation(self.simulation.as_ref(), &fee.confirm_data) {
            Some(simulation) => Some(self.service.simulation_state(input_type.clone(), simulation).await?),
            None => None,
        };
        Ok(GemConfirmFeeLoad { simulation, ..fee })
    }
}

#[uniffi::export]
impl GemConfirmation {
    pub fn screen(&self) -> GemConfirmScreen {
        GemConfirmScreen::initial(self.simulation.as_ref())
    }

    pub fn change_fee(&self, change: GemNetworkFeeChange) -> bool {
        let loaded = self.stored().as_ref().map(|state| state.load.fee_asset.id.clone());
        self.update_options(|options| options.on_fee_change(change, loaded))
    }

    pub fn change_payment_asset(&self, asset_id: AssetId) -> bool {
        let transfer = self.transfer();
        self.update_options(|options| options.on_payment_asset(asset_id, &transfer))
    }

    pub fn header(&self, screen: GemConfirmScreen) -> GemConfirmHeader {
        let transfer = self.transfer();
        let stored = self.stored();
        header::header(&transfer, self.simulation.as_ref(), stored.as_ref().map(|state| &state.load), self.service.get_currency(), &screen)
    }

    pub fn view_state(&self, screen: GemConfirmScreen) -> GemConfirmViewState {
        let state = self.stored().clone();
        let load = state.as_ref().map(|state| &state.load);
        let transfer = self.transfer();
        let send_started = screen.send_started();
        let rows = self
            .row_contents(load.and_then(|load| load.address_name.clone()))
            .into_iter()
            .map(|content| match content {
                GemConfirmRowContent::PaymentAsset { title, symbol, link, asset_ids } => GemConfirmRowContent::PaymentAsset {
                    title,
                    link: link.closed(screen.phase == super::model::GemConfirmPhase::Loading || send_started),
                    symbol,
                    asset_ids,
                },
                content => content,
            })
            .collect();
        let load_error = screen.failure.as_ref().filter(|failure| failure.stage == GemConfirmStage::Load).map(|failure| failure.error.clone());
        let verification = transfer.verification();
        let details = self.details(&transfer, load);
        let sheet = load_error.clone().filter(|_| screen.presents_sheet()).and_then(|error| self.error_info(error));
        GemConfirmViewState {
            button: screen.button().authenticated(self.authentication),
            details,
            fee_row: GemConfirmFeeRow::new(
                screen.fee_value(load.cloned()),
                load.map(|load| load.fee_asset.clone()).unwrap_or_else(|| transfer.fee_asset()),
                GemConfirmRowLink::new(state.as_ref().is_some_and(|state| state.confirm_data.is_some() || state.load.shows_fee_assets())).closed(send_started),
            ),
            title: transfer.title(),
            sections: super::rules::confirm_sections(
                rows,
                transfer.payment_message(),
                self.simulation_warnings(state.as_ref()),
                load.and_then(|load| load.simulation.simulation.clone()),
                verification.is_some(),
                load_error,
            ),
            verification,
            sheet,
        }
    }

    pub fn network_fee_screen(&self, format: GemNumberFormat) -> Option<GemNetworkFeeScreen> {
        let stored = self.stored();
        Some(stored.as_ref()?.network_fee_screen(self.service.get_currency(), format))
    }

    pub fn error_info(&self, error: GemConfirmError) -> Option<GemConfirmErrorInfo> {
        let transfer = self.transfer();
        let (prices, fee_asset_id) = match self.stored().as_ref() {
            Some(state) => (state.load.metadata.prices.clone(), state.load.fee_asset.id.clone()),
            None => (Vec::new(), transfer.fee_asset().id),
        };
        super::error::confirm_error_info(error, prices, self.service.get_currency(), transfer.input_asset().id, fee_asset_id)
    }

    pub async fn submit(&self) -> Result<GemSubmitResult, GemConfirmError> {
        let Some(ConfirmState {
            load: GemConfirmLoad { fee: Some(fee), .. },
            confirm_data: Some(confirm_data),
            swap,
        }) = self.stored().clone()
        else {
            return Err(GemConfirmError::Load {
                msg: "confirm input is not loaded".to_string(),
            });
        };
        let amount = match fee.amount {
            GemTransferAmountResult::Amount { amount } => amount,
            GemTransferAmountResult::Error { error } => return Err(error),
        };
        let input = SendInput {
            wallet: self.wallet.clone(),
            simulation: self.simulation.clone().or_else(|| confirm_data.simulation.clone()),
            confirm: confirm_data,
            value: amount.value,
            network_fee: amount.network_fee,
            swap_quote: swap.and_then(|swap| swap.quote),
        };
        Box::pin(self.service.submit(input)).await
    }

    pub fn transfer(&self) -> GemTransferData {
        self.transfer.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    pub async fn state(&self) -> Result<GemConfirmLoad, GemConfirmError> {
        if let Some(load) = self.stored().as_ref().map(|state| state.load.clone()) {
            return Ok(load);
        }
        let input = self.service.confirm_input(self.wallet.clone(), self.transfer())?;
        let load = self.service.state(self.wallet.id.clone(), &input, self.simulation.clone()).await?;
        Ok(self.stored().get_or_insert(ConfirmState { load, confirm_data: None, swap: None }).load.clone())
    }

    pub async fn load(&self) -> Result<GemConfirmLoad, GemConfirmError> {
        let load = self.latest_load.fetch_add(1, Ordering::SeqCst) + 1;
        let options = self.options().clone();
        if let Some(asset_id) = options.asset_id.clone() {
            self.load_payment_asset(asset_id).await?;
        }
        let transfer = self.transfer();
        self.service.confirm().validate_account_control(&self.wallet.id, &transfer.input_type)?;
        if transfer.verification().is_some() {
            return self.state().await;
        }
        let result = Box::pin(self.load_screen(&options)).await;
        self.store_latest(load, result)
    }
}

impl GemConfirmation {
    async fn load_payment_asset(&self, asset_id: AssetId) -> Result<(), GemConfirmError> {
        let transfer = self.transfer();
        if !asset_pick_needs_reload(&transfer.input_asset().id, &asset_id, transfer.verification().as_ref()) {
            return Ok(());
        }
        let TransactionInputType::Payment { invoice, .. } = transfer.input_type else {
            return Err(GemConfirmError::Load {
                msg: "Transfer is not a payment".to_string(),
            });
        };
        let addresses = self.wallet.accounts.iter().map(|account| ChainAddress::new(account.chain, account.address.clone())).collect();
        let transfer = match self.service.payment().select_asset(&invoice.link, addresses, asset_id).await? {
            GemPaymentLoad::Sign { transfer } => transfer,
            GemPaymentLoad::Verify { invoice, asset_id, url } => self.service.payment().quote_transfer_data(invoice, asset_id, PaymentVerification { url }).await?,
        };
        *self.transfer.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = transfer;
        *self.stored() = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use futures::executor::block_on;
    use num_bigint::BigInt;
    use primitives::swap::SwapData;
    use primitives::{
        Account, AccountStatuses, AddressStatus, Asset, AssetId, Chain, FeePriority, NFTAsset, PaymentInvoice, PaymentQuote, SimulationBalanceChange, SimulationResult, SimulationWarning, TransactionInputType, TransferDataExtra, Wallet,
        WalletId,
    };

    use std::sync::atomic::{AtomicUsize, Ordering};

    use primitives::{AddressName, AddressType, VerificationStatus};

    use super::super::error::{GemConfirmErrorDisplay, GemConfirmErrorSheet};
    use super::super::model::{GemConfirmAction, GemConfirmFeeValue, GemConfirmPhase, GemConfirmRowLink, GemFeeRateKind};
    use super::super::testkit::{ConfirmTestkit, TEST_TRON_RECIPIENT, mock_bitcoin_transfer, mock_bitcoin_wallet, mock_tempo_node, mock_tron_dapp_transfer, mock_tron_transfer, mock_tron_wallet, mock_unlimited_approval_simulation};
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
    use crate::services::confirm::{
        ConfirmState, GemConfirmDetails, GemConfirmError, GemConfirmFeeSelection, GemConfirmLoad, GemConfirmRowContent, GemConfirmScreen, GemConfirmSection, GemConfirmViewState, GemNetworkFeeChange,
    };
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
            let confirmation = testkit.service.confirmation(wallet.clone(), transfer, None);

            let state = confirmation.state().await.unwrap();

            assert_eq!(state.sender.address, wallet.accounts[0].address);
            assert_eq!(state.sender.chain, Chain::Tron);
            assert_eq!(state.metadata.asset_balance.available, 100u32.into());
            assert_eq!(state.metadata.fee_asset_balance.available, 100u32.into());
            assert_eq!(*testkit.balances.requests.lock().unwrap(), vec![wallet.id.clone()]);

            assert!(confirmation.load().await.is_err());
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
        let confirmation = testkit.service.confirmation(wallet, transfer, None);
        let screen = confirmation.screen();

        let state = confirmation.view_state(screen.clone());

        assert_eq!(state.button, screen.button().authenticated(confirmation.authentication));
        assert_eq!(state.fee_row, super::super::GemConfirmFeeRow::new(screen.fee_value(None), confirmation.transfer().fee_asset(), GemConfirmRowLink::None));
        assert_eq!(confirmation.network_fee_screen(GemNumberFormat { decimal_separator: ".".to_string() }), None, "nothing loaded, no fee screen");
        assert_eq!(details(&state), confirmation.row_contents(None));
        assert_eq!(state.title, confirmation.transfer().title());
        assert_eq!(state.verification, None);
    }

    #[test]
    fn test_view_state_carries_the_sheet_a_load_failure_presents() {
        let wallet = mock_tron_wallet();
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let confirmation = testkit.service.confirmation(wallet, mock_tron_transfer(10.into()), None);
        let failed = confirmation.screen().on_load_failed(GemConfirmError::ScanMalicious);

        let state = confirmation.view_state(failed);

        assert_eq!(state.sections.last(), Some(&GemConfirmSection::NetworkFee), "the suspicious-address notice replaces the error row");
        assert_eq!(state.sheet.map(|info| info.sheet), Some(GemConfirmErrorSheet::Malicious));
        assert_eq!(confirmation.view_state(confirmation.screen().on_load_failed(GemConfirmError::Offline)).sheet, None, "an error without a sheet stays in its row");
    }

    #[test]
    fn test_an_externally_controlled_account_opens_its_warning_and_closes_confirm() {
        block_on(async {
            let wallet = Wallet::mock_with_accounts(vec![mock_tron_wallet().accounts[0].clone(), Account::mock(Chain::Ethereum, TEST_EVM_SENDER)]);
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let statuses = [
                AccountStatuses::mock(Chain::Tron, vec![AddressStatus::ExternallyControlled]),
                AccountStatuses::mock(Chain::Ethereum, vec![AddressStatus::SmartAccount7702]),
            ];
            testkit.wallet_preferences.set_account_statuses(wallet.id.clone(), &statuses).unwrap();
            let (tron, ethereum) = (Asset::from_chain(Chain::Tron), Asset::from_chain(Chain::Ethereum));
            let confirmation = |input_type| testkit.service.clone().confirmation(wallet.clone(), GemTransferData::mock(input_type), None);
            let swap = |from_asset: &Asset, to_asset: &Asset| TransactionInputType::Swap {
                from_asset: from_asset.clone(),
                to_asset: to_asset.clone(),
                swap_data: SwapData::mock(),
            };
            let error = GemConfirmError::ExternallyControlledAccount { chain: Chain::Tron };

            for input_type in [
                TransactionInputType::Transfer { asset: tron.clone() },
                TransactionInputType::TransferNft {
                    asset: tron.clone(),
                    nft_asset: NFTAsset::mock(),
                },
                swap(&tron, &ethereum),
                swap(&ethereum, &tron),
            ] {
                assert_eq!(confirmation(input_type.clone()).load().await.unwrap_err(), error, "{input_type:?}");
            }
            assert_ne!(confirmation(TransactionInputType::Transfer { asset: ethereum }).load().await.unwrap_err(), error, "a smart account still signs");

            let confirmation = confirmation(TransactionInputType::Transfer { asset: tron });
            let state = confirmation.view_state(confirmation.screen().on_load_failed(error));
            assert_eq!(state.button.state, GemButtonState::Disabled);
            assert_eq!(state.sheet.map(|info| info.sheet), Some(GemConfirmErrorSheet::ExternallyControlledAccount { chain: Chain::Tron }));
        });
    }

    #[test]
    fn test_a_bitcoin_send_without_utxos_keeps_the_fee_options_above_its_balance_error() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(129_576, &[]);
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None);

            let load = confirmation.load().await.unwrap();
            let fee = load.fee.clone().unwrap().value;
            let screen = confirmation.screen().on_loaded(load);
            let state = confirmation.view_state(screen.clone());
            let rates = confirmation.network_fee_screen(GemNumberFormat { decimal_separator: ".".to_string() }).and_then(|screen| screen.rates).unwrap();

            assert_eq!(screen.phase, GemConfirmPhase::Ready);
            assert_eq!(screen.button().state, GemButtonState::Disabled);
            assert_eq!(state.fee_row.link, GemConfirmRowLink::Enabled);
            assert_eq!(
                rates.rows.into_iter().map(|row| row.kind).collect::<Vec<_>>(),
                vec![GemFeeRateKind::Priority { priority: FeePriority::Normal }, GemFeeRateKind::Priority { priority: FeePriority::Fast }, GemFeeRateKind::Custom,],
            );
            assert_eq!(
                state.sections.last(),
                Some(&GemConfirmSection::Error {
                    error: GemConfirmError::InsufficientBalance {
                        asset: Asset::mock_btc(),
                        requirement: GemBalanceRequirement::new(BigInt::from(10_000) + fee, 0u64.into()),
                    },
                }),
            );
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
        let confirmation = testkit.service.clone().confirmation(wallet, transfer, None);
        (testkit, confirmation)
    }

    #[test]
    fn test_a_reload_starts_from_the_held_fee_asset() {
        block_on(async {
            let fee_loads = Arc::new(AtomicUsize::new(0));
            let (_testkit, confirmation) = tempo_confirmation(GemAssetBalance::zero(TEMPO_PATHUSD.id.clone()), fee_loads.clone());

            assert_eq!(confirmation.load().await.unwrap().fee_asset, *TEMPO_USDT0);
            assert_eq!(fee_loads.load(Ordering::SeqCst), 2, "the default fee token is not held, so the fee is loaded again with a held one");

            confirmation.load().await.unwrap();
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

            assert_eq!(confirmation.load().await.unwrap().fee_asset, *TEMPO_PATHUSD);
            assert!(!confirmation.change_fee(GemNetworkFeeChange::default()), "saving without a pick is not a change");
            assert!(!confirmation.change_fee(GemNetworkFeeChange::fee_asset(&TEMPO_PATHUSD.id)), "the fee token already loaded is not a change");
            assert!(confirmation.change_fee(GemNetworkFeeChange::fee_asset(&TEMPO_USDT0.id)));
            assert!(!confirmation.change_fee(GemNetworkFeeChange::fee_asset(&TEMPO_USDT0.id)), "picking it again before the reload is not a change");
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
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), transfer, None);
            let normal = GemConfirmFeeSelection::Priority {
                priority: confirmation.transfer().default_fee_priority(),
            };

            confirmation.load().await.unwrap();
            assert!(confirmation.change_fee(GemNetworkFeeChange::selection(GemConfirmFeeSelection::Custom {
                base_fee: None,
                rate: Some(BigInt::from(170)),
            })));
            let error = confirmation.load().await.unwrap_err();
            assert_eq!(error.display(), GemConfirmErrorDisplay::DustThreshold { chain: Chain::Bitcoin });
            let state = confirmation.view_state(confirmation.screen().on_load_failed(error));

            assert_eq!(state.fee_row.value, GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() });
            assert_eq!(state.fee_row.link, GemConfirmRowLink::Enabled, "the fee that failed is the one the user has to change");
            assert!(confirmation.network_fee_screen(GemNumberFormat { decimal_separator: ".".to_string() }).and_then(|screen| screen.rates).is_some());

            assert!(confirmation.change_fee(GemNetworkFeeChange::selection(normal)));
            let load = confirmation.load().await.unwrap();
            assert_eq!(confirmation.screen().on_loaded(load).action(), Some(GemConfirmAction::Execute));
        });
    }

    #[test]
    fn test_a_failed_first_load_has_no_fee_options_to_open() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let confirmation = testkit.service.confirmation(wallet, mock_tron_transfer(10.into()), None);

            let error = confirmation.load().await.unwrap_err();
            let state = confirmation.view_state(confirmation.screen().on_load_failed(error));

            assert_eq!(state.fee_row.link, GemConfirmRowLink::None);
        });
    }

    #[test]
    fn test_a_sending_screen_keeps_the_fee_row_closed() {
        block_on(async {
            let testkit = ConfirmTestkit::with_bitcoin_utxos(100_000, &[100_000]);
            let confirmation = testkit.service.confirmation(mock_bitcoin_wallet(), mock_bitcoin_transfer(10_000.into()), None);
            let ready = confirmation.screen().on_loaded(confirmation.load().await.unwrap());
            let sending = ready.on_execute_started();

            assert_eq!(confirmation.view_state(ready).fee_row.link, GemConfirmRowLink::Enabled);
            assert_eq!(
                confirmation.view_state(sending.clone()).fee_row.link,
                GemConfirmRowLink::Disabled,
                "a new fee would reload the screen under the transaction being sent"
            );
            assert_eq!(confirmation.view_state(sending.on_execute_failed(GemConfirmError::Offline)).fee_row.link, GemConfirmRowLink::Enabled);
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
        let confirmation = testkit.service.confirmation(wallet, transfer, None);
        let link = |screen: GemConfirmScreen| {
            details(&confirmation.view_state(screen)).into_iter().find_map(|row| match row {
                GemConfirmRowContent::PaymentAsset { link, .. } => Some(link),
                _ => None,
            })
        };
        let ready = GemConfirmScreen {
            phase: GemConfirmPhase::Ready,
            ..GemConfirmScreen::initial(None)
        };
        let sending = ready.on_execute_started();

        assert_eq!(link(GemConfirmScreen::initial(None)), Some(GemConfirmRowLink::Disabled), "the row keeps its arrow while the screen loads");
        assert_eq!(link(ready), Some(GemConfirmRowLink::Enabled));
        assert_eq!(link(sending.clone()), Some(GemConfirmRowLink::Disabled), "another asset would reload the screen under the payment being sent");
        assert_eq!(link(sending.on_execute_failed(GemConfirmError::Offline)), Some(GemConfirmRowLink::Enabled));
    }

    #[test]
    fn test_view_state_reads_the_authentication_once_per_screen() {
        let wallet = mock_tron_wallet();
        let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
        let transfer = mock_tron_transfer(10.into());
        let confirmation = testkit.service.confirmation(wallet, transfer, None);
        let screen = confirmation.screen();

        for _ in 0..3 {
            confirmation.view_state(screen.clone());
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
        let confirmation = testkit.service.clone().confirmation(wallet.clone(), swap, None);

        assert_eq!(
            confirmation.view_state(confirmation.screen()).details,
            Some(GemConfirmDetails::Swap {
                details: swap_quote_details(swap_data.quote, from_asset, to_asset, None, None, Currency::USD),
            }),
            "a swap shows its quote before the load prices it"
        );

        let transfer = testkit.service.confirmation(wallet, GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_eth() }), None);
        assert_eq!(transfer.view_state(transfer.screen()).details, None);
    }

    #[test]
    fn test_view_state_names_the_recipient_from_the_last_stored_load() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let transfer = mock_tron_transfer(0.into());
            let confirmation = testkit.service.confirmation(wallet, transfer, None);
            let name = AddressName::mock(TEST_TRON_RECIPIENT, "Friend", AddressType::Address, VerificationStatus::Verified);
            let named = GemConfirmLoad {
                address_name: Some(name.clone()),
                ..confirmation.state().await.unwrap()
            };
            let load = confirmation.latest_load.fetch_add(1, Ordering::SeqCst) + 1;
            assert!(confirmation.store_latest(load, Ok(ConfirmState { load: named, confirm_data: None, swap: None })).is_ok());

            assert_eq!(details(&confirmation.view_state(confirmation.screen())), confirmation.row_contents(Some(name.clone())));

            let failed = confirmation.latest_load.fetch_add(1, Ordering::SeqCst) + 1;
            assert!(confirmation.store_latest(failed, Err(GemConfirmError::Offline)).is_err());
            assert_eq!(
                details(&confirmation.view_state(confirmation.screen())),
                confirmation.row_contents(Some(name)),
                "a failed reload keeps the name the screen already shows"
            );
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
        let confirmation = testkit.service.confirmation(wallet, transfer, Some(simulation));

        let state = confirmation.view_state(confirmation.screen());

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
    fn test_a_load_overtaken_by_a_newer_one_is_cancelled_and_not_stored() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let transfer = mock_tron_transfer(0.into());
            let confirmation = testkit.service.confirmation(wallet, transfer, None);
            let shown = confirmation.state().await.unwrap();
            let stale = GemConfirmLoad {
                address_name: Some(AddressName::mock(TEST_TRON_RECIPIENT, "stale", AddressType::Address, VerificationStatus::Unverified)),
                ..shown
            };

            let older = confirmation.latest_load.fetch_add(1, Ordering::SeqCst) + 1;
            let newer = confirmation.latest_load.fetch_add(1, Ordering::SeqCst) + 1;

            let state = |load: GemConfirmLoad| Ok(ConfirmState { load, confirm_data: None, swap: None });
            assert_eq!(confirmation.store_latest(older, state(stale.clone())).unwrap_err(), GemConfirmError::Cancelled);
            assert_eq!(confirmation.store_latest(older, Err(GemConfirmError::Offline)).unwrap_err(), GemConfirmError::Cancelled);
            assert!(confirmation.state().await.unwrap().address_name.is_none());

            assert!(confirmation.store_latest(newer, state(stale)).is_ok());
            assert!(confirmation.state().await.unwrap().address_name.is_some());
        });
    }

    #[test]
    fn test_execute_refuses_a_confirmation_without_a_preload() {
        block_on(async {
            let wallet = mock_tron_wallet();
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let transfer = mock_tron_transfer(0.into());
            let confirmation = testkit.service.confirmation(wallet, transfer, None);

            assert!(matches!(confirmation.submit().await, Err(GemConfirmError::Load { .. })));
            confirmation.state().await.unwrap();
            assert!(matches!(confirmation.submit().await, Err(GemConfirmError::Load { .. })));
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
            let confirmation = testkit.service.confirmation(wallet, transfer, Some(simulation.clone()));

            let state = confirmation.state().await.unwrap();

            assert_eq!(state.simulation.warnings.len(), 1);
            assert!(state.simulation.simulation.is_none());
        });
    }

    #[test]
    fn test_load_payment_asset() {
        block_on(async {
            let wallet = Wallet::mock_with_accounts(vec![Account::mock(Chain::Ethereum, "0x0000000000000000000000000000000000000001")]);
            let testkit = ConfirmTestkit::new(wallet.clone(), wallet.clone());
            let confirmation = |input_type| testkit.service.clone().confirmation(wallet.clone(), GemTransferData::mock(input_type), None);
            let ethereum = Asset::from_chain(Chain::Ethereum);
            let sent = confirmation(TransactionInputType::Transfer { asset: ethereum.clone() });
            let paid = confirmation(TransactionInputType::mock_payment(ethereum.clone(), TransferDataExtra::mock()));

            assert_eq!(
                sent.load_payment_asset(AssetId::from_chain(Chain::SmartChain)).await.map_err(|error| error.to_string()),
                Err("Transfer is not a payment".to_string())
            );
            assert_eq!(paid.load_payment_asset(ethereum.id).await.map_err(|error| error.to_string()), Ok(()), "the asset already paid with is not loaded again");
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
                let confirmation = testkit.service.clone().confirmation(wallet.clone(), mock_tron_dapp_transfer(), Some(mock_unlimited_approval_simulation(usdt.id.clone())));
                confirmation.state().await.unwrap();

                assert_eq!(confirmation.header(confirmation.screen()).header, GemTransactionHeader::Value { header: expected });
            }
        });
    }
}
