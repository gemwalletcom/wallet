use primitives::{Asset, AssetId, PaymentLink, SimulationResult, TransferAmount, Wallet};

use crate::models::button::GemButtonState;
use crate::models::placeholder::EMPTY_VALUE;
use crate::services::assets::model::GemFeeText;
use crate::services::transfer::GemTransferData;
use crate::services::wallet::GemKeystoreAuthentication;

use super::error::{GemConfirmError, GemConfirmErrorSheet};
use super::model::{
    ConfirmState, ConfirmTransaction, GemConfirmAction, GemConfirmButton, GemConfirmButtonKind, GemConfirmFeeRow, GemConfirmFeeSelection, GemConfirmFeeValue, GemConfirmLoad, GemConfirmLoadOptions, GemConfirmRowLink, GemFeeAsset,
    GemSubmitOutcome, GemSubmitResult, SendInput,
};
use super::rules::asset_pick_needs_reload;

#[derive(Debug, Clone, PartialEq)]
pub struct ConfirmRequest {
    pub id: u64,
    pub options: GemConfirmLoadOptions,
}

impl ConfirmRequest {
    pub(super) fn next(&self, options: GemConfirmLoadOptions) -> Self {
        Self { id: self.id + 1, options }
    }
}

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
pub enum ConfirmPhase {
    Loading,
    Ready,
    Failed { error: GemConfirmError },
    AwaitingSubmit { input: SendInput },
    Submitting,
    Sent,
}

#[derive(Debug, Clone)]
pub struct ConfirmSession {
    pub request: ConfirmRequest,
    pub phase: ConfirmPhase,
    pub transfer: GemTransferData,
    pub state: Option<ConfirmState>,
    pub shown_sheet: Option<GemConfirmErrorSheet>,
}

impl ConfirmSession {
    pub(super) fn new(transfer: &GemTransferData) -> Self {
        Self {
            request: ConfirmRequest {
                id: 1,
                options: GemConfirmLoadOptions::initial(transfer),
            },
            phase: ConfirmPhase::Loading,
            transfer: transfer.clone(),
            state: None,
            shown_sheet: None,
        }
    }

    pub(super) fn load(&self) -> Option<&GemConfirmLoad> {
        self.state.as_ref().map(|state| &state.load)
    }

    pub(super) fn fee_asset(&self) -> Asset {
        let picked = self.picked_fee_asset().map(|fee_asset| &fee_asset.asset);
        let loaded = self.load().map(|load| &load.fee_asset);
        picked.or(loaded).cloned().unwrap_or_else(|| self.transfer.fee_asset())
    }

    pub(super) fn picked_fee_asset(&self) -> Option<&GemFeeAsset> {
        let picked = self.request.options.fee_asset_id.as_ref()?;
        self.load()?.fee_assets.iter().find(|fee_asset| fee_asset.asset.id == *picked)
    }

    pub(super) fn is_loading(&self) -> bool {
        match self.phase {
            ConfirmPhase::Loading => true,
            ConfirmPhase::Ready | ConfirmPhase::Failed { .. } | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => false,
        }
    }

    pub(super) fn loading(&self, revision: u64) -> Option<&ConfirmRequest> {
        (self.is_loading() && self.request.id == revision).then_some(&self.request)
    }

    pub(super) fn transfer_to_preload(&self, revision: u64) -> Option<&GemTransferData> {
        (self.loading(revision).is_some() && self.state.is_none()).then_some(&self.transfer)
    }

    pub(super) fn payment_pick(&self, revision: u64) -> Option<(PaymentLink, AssetId)> {
        let picked = self.loading(revision)?.options.asset_id.clone()?;
        let invoice = self.transfer.input_type.get_payment_invoice()?;
        asset_pick_needs_reload(&self.transfer.input_asset().id, &picked, invoice.verification.as_ref()).then(|| (invoice.link.clone(), picked))
    }

    pub(super) fn is_sending(&self) -> bool {
        match self.phase {
            ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting => true,
            ConfirmPhase::Loading | ConfirmPhase::Ready | ConfirmPhase::Failed { .. } | ConfirmPhase::Sent => false,
        }
    }

    fn send_started(&self) -> bool {
        match self.phase {
            ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => true,
            ConfirmPhase::Loading | ConfirmPhase::Ready | ConfirmPhase::Failed { .. } => false,
        }
    }

    pub(super) fn is_locked(&self) -> bool {
        self.is_loading() || self.send_started()
    }

    pub(super) fn load_error(&self) -> Option<&GemConfirmError> {
        match &self.phase {
            ConfirmPhase::Ready => self.state.as_ref()?.amount_error(),
            ConfirmPhase::Failed { error } => Some(error),
            ConfirmPhase::Loading | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => None,
        }
    }

    pub(super) fn sheet(&self) -> Option<GemConfirmErrorSheet> {
        self.load_error()?.sheet().filter(|sheet| self.shown_sheet.as_ref() != Some(sheet))
    }

    fn sendable(&self) -> Option<(&ConfirmTransaction, &TransferAmount)> {
        match self.phase {
            ConfirmPhase::Ready => self.state.as_ref()?.sendable(),
            ConfirmPhase::Loading | ConfirmPhase::Failed { .. } | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => None,
        }
    }

    fn fee_text(&self) -> Option<GemFeeText> {
        let ConfirmState { load, transaction } = self.state.as_ref()?;
        let fee = &transaction.as_ref()?.fee.formatted;
        let includes_network_fee = self.load_error().is_some_and(|error| error.includes_network_fee(&load.fee_asset.id));
        Some(match (includes_network_fee, load.shows_fee_assets()) {
            (true, _) => fee.text_with_amount(),
            (false, true) => fee.text_with_symbol(&load.fee_asset.symbol),
            (false, false) => fee.text(),
        })
    }

    fn start_load(&mut self, options: GemConfirmLoadOptions) {
        match self.phase {
            ConfirmPhase::Loading | ConfirmPhase::Ready => {}
            ConfirmPhase::Failed { .. } => self.shown_sheet = None,
            ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => return,
        }
        self.request = self.request.next(options);
        self.phase = ConfirmPhase::Loading;
    }

    fn change_options(&mut self, options: GemConfirmLoadOptions) {
        if options != self.request.options {
            self.start_load(options);
        }
    }

    fn settle(&mut self, phase: ConfirmPhase) {
        self.phase = phase;
        if self.load_error().and_then(GemConfirmError::sheet).is_none() {
            self.shown_sheet = None;
        }
    }

    pub(super) fn button(&self) -> GemConfirmButton {
        let button = |kind, state| GemConfirmButton {
            kind,
            state,
            icon: GemKeystoreAuthentication::None,
        };
        match (self.action(), &self.phase) {
            (Some(GemConfirmAction::Load), _) => button(GemConfirmButtonKind::Retry, GemButtonState::Enabled),
            (Some(GemConfirmAction::Execute), _) => button(GemConfirmButtonKind::Confirm, GemButtonState::Enabled),
            (None, ConfirmPhase::Loading | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting) => button(GemConfirmButtonKind::Confirm, GemButtonState::Loading),
            (
                None,
                ConfirmPhase::Failed {
                    error: GemConfirmError::AccountMissing { .. },
                },
            ) => button(GemConfirmButtonKind::AccountMissing, GemButtonState::Disabled),
            (None, ConfirmPhase::Ready | ConfirmPhase::Failed { .. } | ConfirmPhase::Sent) => button(GemConfirmButtonKind::Confirm, GemButtonState::Disabled),
        }
    }

    pub(super) fn fee_row(&self) -> GemConfirmFeeRow {
        let has_details = self.state.as_ref().is_some_and(ConfirmState::has_fee_details);
        GemConfirmFeeRow::new(self.fee_value(), self.fee_asset(), GemConfirmRowLink::new(has_details).closed(self.send_started()))
    }

    pub(super) fn fee_value(&self) -> GemConfirmFeeValue {
        let unavailable = || GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() };
        match self.phase {
            ConfirmPhase::Loading => GemConfirmFeeValue::Loading,
            ConfirmPhase::Failed { .. } => unavailable(),
            ConfirmPhase::Ready | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => match self.fee_text() {
                Some(text) => GemConfirmFeeValue::Ready { text },
                None => unavailable(),
            },
        }
    }

    pub(super) fn action(&self) -> Option<GemConfirmAction> {
        match &self.phase {
            ConfirmPhase::Loading | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => None,
            ConfirmPhase::Failed { error } => error.can_retry().then_some(GemConfirmAction::Load),
            ConfirmPhase::Ready => self.sendable().map(|_| GemConfirmAction::Execute),
        }
    }

    pub(super) fn on_reload(&mut self) {
        self.start_load(self.request.options.clone());
    }

    pub(super) fn on_refresh(&mut self) {
        match self.phase {
            ConfirmPhase::Ready if self.transfer.verification().is_none() => self.on_reload(),
            ConfirmPhase::Ready | ConfirmPhase::Loading | ConfirmPhase::Failed { .. } | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => {}
        }
    }

    pub(super) fn on_fee_selection(&mut self, selection: GemConfirmFeeSelection) {
        self.change_options(self.request.options.on_fee_selection(selection));
    }

    pub(super) fn on_fee_asset(&mut self, asset_id: AssetId) {
        let loaded = self.load().map(|load| load.fee_asset.id.clone());
        self.change_options(self.request.options.on_fee_asset(asset_id, loaded));
    }

    pub(super) fn on_payment_asset(&mut self, asset_id: AssetId) {
        if self.transfer.input_type.get_payment_invoice().is_none() {
            return;
        }
        self.change_options(self.request.options.on_payment_asset(asset_id, &self.transfer));
    }

    pub(super) fn on_payment_quoted(&mut self, revision: u64, transfer: GemTransferData) {
        if self.loading(revision).is_some() {
            self.transfer = transfer;
            self.state = None;
            self.shown_sheet = None;
        }
    }

    pub(super) fn on_preloaded(&mut self, revision: u64, load: GemConfirmLoad) {
        if self.loading(revision).is_some() && self.state.is_none() {
            self.state = Some(ConfirmState::preloaded(load));
        }
    }

    pub(super) fn on_loaded(&mut self, request: ConfirmRequest, state: ConfirmState) {
        if self.loading(request.id).is_some() {
            self.request = request;
            if let Some(transaction) = &state.transaction {
                self.transfer = transaction.data.input.transfer.clone();
            }
            self.state = Some(state);
            self.settle(ConfirmPhase::Ready);
        }
    }

    pub(super) fn on_load_failed(&mut self, revision: u64, error: GemConfirmError) {
        if self.loading(revision).is_some() {
            self.settle(ConfirmPhase::Failed { error });
        }
    }

    pub(super) fn on_sheet_shown(&mut self, revision: u64) {
        if self.request.id == revision
            && let Some(sheet) = self.sheet()
        {
            self.shown_sheet = Some(sheet);
        }
    }

    pub(super) fn on_prepare_submit(&mut self, revision: u64, wallet: &Wallet, simulation: Option<&SimulationResult>) -> bool {
        let Some((transaction, amount)) = self.sendable().filter(|_| self.request.id == revision) else {
            return false;
        };
        self.phase = ConfirmPhase::AwaitingSubmit {
            input: transaction.send_input(amount, wallet, simulation),
        };
        true
    }

    pub(super) fn on_submit(&mut self) -> Option<SendInput> {
        match std::mem::replace(&mut self.phase, ConfirmPhase::Submitting) {
            ConfirmPhase::AwaitingSubmit { input } => Some(input),
            phase @ (ConfirmPhase::Loading | ConfirmPhase::Ready | ConfirmPhase::Failed { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent) => {
                self.phase = phase;
                None
            }
        }
    }

    pub(super) fn on_submit_cancelled(&mut self) {
        match self.phase {
            ConfirmPhase::AwaitingSubmit { .. } => self.phase = ConfirmPhase::Ready,
            ConfirmPhase::Loading | ConfirmPhase::Ready | ConfirmPhase::Failed { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => {}
        }
    }

    pub(super) fn on_submitted(&mut self, result: Result<GemSubmitResult, GemConfirmError>) -> GemSubmitOutcome {
        let outcome = match result {
            Ok(result) => GemSubmitOutcome::Done { result },
            Err(error) => error.submit_outcome(),
        };
        match self.phase {
            ConfirmPhase::Submitting => {
                self.phase = match &outcome {
                    GemSubmitOutcome::Done { .. } | GemSubmitOutcome::PartialBroadcast { .. } => ConfirmPhase::Sent,
                    GemSubmitOutcome::Failed { .. } | GemSubmitOutcome::Cancelled | GemSubmitOutcome::Skipped => ConfirmPhase::Ready,
                }
            }
            ConfirmPhase::Loading | ConfirmPhase::Ready | ConfirmPhase::Failed { .. } | ConfirmPhase::AwaitingSubmit { .. } | ConfirmPhase::Sent => {}
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use primitives::currency::Currency;
    use primitives::{Asset, Chain, FeePriority, PaymentInvoice, PaymentQuote, PaymentVerification, TransferAmount};

    use super::super::model::{GemConfirmFee, GemConfirmSimulation, GemConfirmSimulationState};
    use super::*;
    use crate::formatted_number::GemFormattedNumber;
    use crate::services::assets::rules::fee_amount;
    use crate::services::balance::GemBalanceRequirement;
    use crate::services::localization::GemLocalizedText;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Kind {
        Loading,
        Ready,
        Failed,
        AwaitingSubmit,
        Submitting,
        Sent,
    }

    fn kind(session: &ConfirmSession) -> Kind {
        match session.phase {
            ConfirmPhase::Loading => Kind::Loading,
            ConfirmPhase::Ready => Kind::Ready,
            ConfirmPhase::Failed { .. } => Kind::Failed,
            ConfirmPhase::AwaitingSubmit { .. } => Kind::AwaitingSubmit,
            ConfirmPhase::Submitting => Kind::Submitting,
            ConfirmPhase::Sent => Kind::Sent,
        }
    }

    #[test]
    fn test_every_phase_answers_every_event() {
        #[derive(Debug, Clone, Copy, PartialEq)]
        enum Event {
            Reload,
            Refresh,
            FeeChanged,
            OwnAnswer,
            StaleAnswer,
            OwnFailure,
            StaleFailure,
            OwnPreload,
            StalePreload,
            SheetShown,
            SendStarted,
            StaleSendStarted,
            SendCancelled,
            Submit,
            SendSucceeded,
            SendFailed,
            SendAborted,
            SendPartlyFailed,
        }
        let apply = |session: &ConfirmSession, event: Event| match event {
            Event::Reload => session.reloaded(),
            Event::Refresh => session.refreshed(),
            Event::FeeChanged => session.fee(FeePriority::Fast),
            Event::OwnAnswer => session.loaded(ConfirmState::mock()),
            Event::StaleAnswer => session.with(|session| session.on_loaded(ConfirmRequest { id: 0, ..session.request.clone() }, ConfirmState::mock())),
            Event::OwnFailure => session.failed(GemConfirmError::Offline),
            Event::StaleFailure => session.with(|session| session.on_load_failed(0, GemConfirmError::Offline)),
            Event::OwnPreload => session.preloaded(GemConfirmLoad::mock()),
            Event::StalePreload => session.with(|session| session.on_preloaded(0, GemConfirmLoad::mock())),
            Event::SheetShown => session.sheet_acknowledged(),
            Event::SendStarted => session.tapped(),
            Event::StaleSendStarted => session.with(|session| {
                session.on_prepare_submit(0, &Wallet::mock(), None);
            }),
            Event::SendCancelled => session.cancelled(),
            Event::Submit => session.submitted(),
            Event::SendSucceeded => session.send_result(Ok(GemSubmitResult::new(&["hash".to_string()], None))),
            Event::SendFailed => session.send_result(Err(GemConfirmError::Offline)),
            Event::SendAborted => session.send_result(Err(GemConfirmError::Cancelled)),
            Event::SendPartlyFailed => session.send_result(Err(GemConfirmError::mock_partial_broadcast())),
        };
        let phases = [
            (Kind::Loading, ConfirmSession::mock()),
            (Kind::Ready, ConfirmSession::mock_ready()),
            (Kind::Failed, ConfirmSession::mock().failed(GemConfirmError::Offline)),
            (Kind::AwaitingSubmit, ConfirmSession::mock_ready().tapped()),
            (Kind::Submitting, ConfirmSession::mock_submitting()),
            (Kind::Sent, ConfirmSession::mock_submitting().send_result(Err(GemConfirmError::mock_partial_broadcast()))),
        ];
        let expected = |phase: Kind, event: Event| match (phase, event) {
            (Kind::Loading, Event::OwnAnswer) => Kind::Ready,
            (Kind::Loading, Event::OwnFailure) => Kind::Failed,
            (Kind::Ready, Event::Reload | Event::Refresh | Event::FeeChanged) => Kind::Loading,
            (Kind::Ready, Event::SendStarted) => Kind::AwaitingSubmit,
            (Kind::Failed, Event::Reload | Event::FeeChanged) => Kind::Loading,
            (Kind::AwaitingSubmit, Event::SendCancelled) => Kind::Ready,
            (Kind::AwaitingSubmit, Event::Submit) => Kind::Submitting,
            (Kind::Submitting, Event::SendFailed | Event::SendAborted) => Kind::Ready,
            (Kind::Submitting, Event::SendSucceeded | Event::SendPartlyFailed) => Kind::Sent,
            _ => phase,
        };
        let changes_in_place = |phase: Kind, event: Event| phase == Kind::Loading && [Event::Reload, Event::FeeChanged, Event::OwnPreload].contains(&event);
        let events = [
            Event::Reload,
            Event::Refresh,
            Event::FeeChanged,
            Event::OwnAnswer,
            Event::StaleAnswer,
            Event::OwnFailure,
            Event::StaleFailure,
            Event::OwnPreload,
            Event::StalePreload,
            Event::SheetShown,
            Event::SendStarted,
            Event::StaleSendStarted,
            Event::SendCancelled,
            Event::Submit,
            Event::SendSucceeded,
            Event::SendFailed,
            Event::SendAborted,
            Event::SendPartlyFailed,
        ];

        for (phase, session) in phases {
            assert_eq!(kind(&session), phase);
            for event in events {
                let after = apply(&session, event);
                assert_eq!(kind(&after), expected(phase, event), "{phase:?} × {event:?}");
                if expected(phase, event) == phase && !changes_in_place(phase, event) {
                    assert_eq!(format!("{after:?}"), format!("{session:?}"), "{phase:?} × {event:?} leaves the session as it was");
                }
            }
        }
    }

    #[test]
    fn test_a_new_load_is_a_new_request() {
        let ready = ConfirmSession::mock_ready();

        assert_eq!(ready.refreshed().request.id, ready.request.id + 1, "a refresh with the same options is still a new request");
        assert_eq!(ready.reloaded().reloaded().request.id, ready.request.id + 2);
        assert_eq!(ready.fee(FeePriority::Normal).request, ready.request, "the fee already loaded is not a change");
        assert_eq!(ready.fee_paid_in(ready.fee_asset().id).request, ready.request, "nor is the asset that already pays it");

        let fast = ready.fee(FeePriority::Fast);
        let back = fast.fee(FeePriority::Normal);
        assert_eq!(back.request.options, ready.request.options);
        assert_eq!(
            kind(&back.with(|session| session.on_loaded(fast.request.clone(), ConfirmState::mock()))),
            Kind::Loading,
            "an answer for the same options asked earlier is not the answer to the latest request"
        );
    }

    #[test]
    fn test_a_preload_fills_the_screen_until_the_first_load() {
        let loading = ConfirmSession::mock();
        let revision = loading.request.id;
        let shown = loading.preloaded(GemConfirmLoad::mock());
        let reloading = ConfirmSession::mock_ready().refreshed().preloaded(GemConfirmLoad::mock());

        assert!(shown.load().is_some());
        assert!(reloading.state.unwrap().transaction.is_some(), "a reload keeps the load it shows");
        assert!(loading.transfer_to_preload(revision).is_some());
        assert!(loading.transfer_to_preload(revision + 1).is_none(), "another request");
        assert!(shown.transfer_to_preload(revision).is_none(), "already shows a load");
        assert!(ConfirmSession::mock_ready().transfer_to_preload(revision).is_none(), "not loading");
    }

    #[test]
    fn test_the_answer_carries_the_fee_asset_the_next_request_starts_from() {
        let started = ConfirmSession::mock();
        let held = ConfirmRequest {
            options: GemConfirmLoadOptions {
                fee_asset_id: Some(Asset::mock_ethereum_usdc().id),
                ..started.request.options.clone()
            },
            ..started.request.clone()
        };
        let shown = started.with(|session| session.on_loaded(held.clone(), ConfirmState::mock()));

        assert_eq!(shown.request, held);
        assert_eq!(shown.refreshed().request.options, held.options, "a refresh asks with the held fee asset");
    }

    #[test]
    fn test_only_a_payment_takes_a_payment_asset() {
        let (eth, usdc) = (Asset::mock_eth(), Asset::mock_ethereum_usdc());
        let ready = ConfirmSession::mock_ready();
        let payment = ConfirmSession::new(&GemTransferData::mock_payment(eth.clone(), PaymentInvoice::mock()));
        let picked = payment.paid_with(usdc.id.clone());
        let same = payment.paid_with(eth.id);

        assert_eq!(ready.paid_with(usdc.id.clone()).request, ready.request);
        assert_eq!(picked.payment_pick(picked.request.id + 1), None, "another request");
        assert_eq!(picked.payment_pick(picked.request.id), Some((PaymentInvoice::mock().link, usdc.id)));
        assert_eq!(same.payment_pick(same.request.id), None, "the asset already shown needs no new quote");
    }

    #[test]
    fn test_a_payment_that_waits_for_verification_is_not_quoted_again_on_the_timer() {
        let invoice = PaymentInvoice {
            verification: Some(PaymentVerification { url: "https://verify".to_string() }),
            ..PaymentInvoice::mock()
        };
        let waiting = ConfirmSession {
            phase: ConfirmPhase::Ready,
            ..ConfirmSession::new(&GemTransferData::mock_payment(Asset::mock_eth(), invoice))
        };

        assert_eq!(waiting.refreshed().request, waiting.request, "each quote replaces the payment options the form is filling in");
        assert_ne!(waiting.reloaded().request, waiting.request);
    }

    #[test]
    fn test_a_quoted_payment_asset_replaces_the_transfer_and_its_old_load() {
        let (eth, usdc) = (Asset::mock_eth(), Asset::mock_ethereum_usdc());
        let invoice = PaymentInvoice {
            quotes: vec![PaymentQuote::mock(eth.id.clone()), PaymentQuote::mock(usdc.id.clone())],
            ..PaymentInvoice::mock()
        };
        let transfer = GemTransferData::mock_payment(usdc.clone(), invoice.clone());
        let picking = ConfirmSession::new(&GemTransferData::mock_payment(eth.clone(), invoice.clone())).preloaded(GemConfirmLoad::mock()).paid_with(usdc.id.clone());
        let quoted = picking.quoted(transfer.clone());
        let late = picking.with(|session| session.on_payment_quoted(session.request.id - 1, transfer));
        let retried = quoted.failed(GemConfirmError::Offline).reloaded();
        let picked_back = retried.paid_with(eth.id.clone());

        assert!(picking.load().is_some(), "the old asset stays until the new one is quoted");
        assert_eq!(quoted.transfer.input_asset(), usdc);
        assert!(quoted.load().is_none(), "the amounts of the old asset are not shown under the new one");
        assert!(quoted.transfer_to_preload(quoted.request.id).is_some(), "the new asset is preloaded");
        assert_eq!(late.transfer.input_asset(), eth, "an answer to an older request is dropped");
        assert_eq!(retried.payment_pick(retried.request.id), None, "a retry loads the asset that failed");
        assert_eq!(picked_back.payment_pick(picked_back.request.id), Some((invoice.link, eth.id)), "another pick is quoted for its own asset");
    }

    #[test]
    fn test_a_load_error_with_an_info_sheet_offers_it_until_it_is_shown() {
        let malicious = ConfirmSession::mock().failed(GemConfirmError::ScanMalicious);
        let shown = malicious.sheet_acknowledged();

        assert_eq!(ConfirmSession::mock().sheet(), None);
        assert_eq!(malicious.sheet(), Some(GemConfirmErrorSheet::Malicious));
        assert_eq!(shown.sheet(), None, "a shown sheet stays closed");
        assert_eq!(shown.reloaded().failed(GemConfirmError::ScanMalicious).sheet(), Some(GemConfirmErrorSheet::Malicious), "a retry that finds it again opens it");
        assert_eq!(
            malicious.with(|session| session.on_sheet_shown(session.request.id + 1)).sheet(),
            Some(GemConfirmErrorSheet::Malicious),
            "an acknowledgement for another revision is not this sheet's"
        );
        assert_eq!(ConfirmSession::mock().failed(GemConfirmError::Offline).sheet(), None);
        assert_eq!(ConfirmSession::mock_submitting().send_result(Err(GemConfirmError::ScanMalicious)).sheet(), None, "a send error stays in its row");
    }

    #[test]
    fn test_a_refresh_that_finds_the_same_problem_leaves_its_sheet_closed() {
        let network_fee_missing = |required: u64| {
            ConfirmState::mock_with_error(GemConfirmError::InsufficientNetworkFee {
                asset: Asset::mock_eth(),
                requirement: Some(GemBalanceRequirement::new(required.into(), 0u64.into())),
            })
        };
        let balance_missing = ConfirmState::mock_with_error(GemConfirmError::mock_insufficient_balance(Asset::mock_eth()));
        let unseen = ConfirmSession::mock().loaded(network_fee_missing(21_000));
        let shown = unseen.sheet_acknowledged();
        let refreshed = shown.refreshed().loaded(network_fee_missing(42_000));
        let resolved = refreshed.refreshed().loaded(ConfirmState::mock());

        assert!(unseen.refreshed().loaded(network_fee_missing(21_000)).sheet().is_some(), "a sheet not yet shown survives a refresh");
        assert_eq!(refreshed.sheet(), None, "a new fee changes the amounts, not the problem");
        assert_eq!(shown.refreshed().fee(FeePriority::Fast).loaded(network_fee_missing(42_000)).sheet(), None, "a fee change during a refresh is still a refresh");
        assert_eq!(refreshed.refreshed().loaded(balance_missing).sheet(), Some(GemConfirmErrorSheet::BalanceRequired), "a different problem opens its own sheet");
        assert!(resolved.refreshed().loaded(network_fee_missing(21_000)).sheet().is_some(), "a problem that comes back after a load without it opens again");
    }

    #[test]
    fn test_another_payment_asset_with_the_same_problem_opens_its_own_sheet() {
        let usdc = Asset::mock_ethereum_usdc();
        let transfer = GemTransferData::mock_payment(Asset::mock_eth(), PaymentInvoice::mock());
        let short_of = |asset: Asset| {
            let mut state = ConfirmState::mock_with_error(GemConfirmError::mock_insufficient_balance(asset));
            state.transaction.as_mut().unwrap().data.input.transfer = transfer.clone();
            state
        };
        let shown = ConfirmSession::new(&transfer).loaded(short_of(Asset::mock_eth())).sheet_acknowledged();
        let quoted = shown.paid_with(usdc.id.clone()).quoted(transfer.clone());

        assert_eq!(shown.sheet(), None);
        assert_eq!(quoted.loaded(short_of(usdc)).sheet(), Some(GemConfirmErrorSheet::BalanceRequired));
    }

    #[test]
    fn test_the_button_follows_the_phase_and_what_can_be_sent() {
        let critical = ConfirmState {
            load: GemConfirmLoad {
                simulation: GemConfirmSimulationState {
                    simulation: Some(GemConfirmSimulation {
                        has_critical_warning: true,
                        ..GemConfirmSimulation::mock()
                    }),
                    ..GemConfirmSimulationState::mock()
                },
                ..GemConfirmLoad::mock()
            },
            ..ConfirmState::mock()
        };
        let loading = ConfirmSession::mock();
        let ready = ConfirmSession::mock_ready();
        let submitting = ConfirmSession::mock_submitting();
        let warned = loading.loaded(critical);

        for (session, kind, state, action) in [
            (loading.clone(), GemConfirmButtonKind::Confirm, GemButtonState::Loading, None),
            (ready.clone(), GemConfirmButtonKind::Confirm, GemButtonState::Enabled, Some(GemConfirmAction::Execute)),
            (ready.tapped(), GemConfirmButtonKind::Confirm, GemButtonState::Loading, None),
            (submitting.clone(), GemConfirmButtonKind::Confirm, GemButtonState::Loading, None),
            (submitting.send_result(Err(GemConfirmError::Offline)), GemConfirmButtonKind::Confirm, GemButtonState::Enabled, Some(GemConfirmAction::Execute)),
            (submitting.send_result(Err(GemConfirmError::mock_partial_broadcast())), GemConfirmButtonKind::Confirm, GemButtonState::Disabled, None),
            (loading.failed(GemConfirmError::Offline), GemConfirmButtonKind::Retry, GemButtonState::Enabled, Some(GemConfirmAction::Load)),
            (loading.failed(GemConfirmError::AccountMissing { chain: Chain::Tron }), GemConfirmButtonKind::AccountMissing, GemButtonState::Disabled, None),
            (loading.failed(GemConfirmError::ScanMalicious), GemConfirmButtonKind::Confirm, GemButtonState::Disabled, None),
            (loading.failed(GemConfirmError::ScanSuspiciousAsset), GemConfirmButtonKind::Confirm, GemButtonState::Disabled, None),
            (loading.loaded(ConfirmState::mock_with_error(GemConfirmError::Offline)), GemConfirmButtonKind::Confirm, GemButtonState::Disabled, None),
            (loading.loaded(ConfirmState::preloaded(GemConfirmLoad::mock())), GemConfirmButtonKind::Confirm, GemButtonState::Disabled, None),
            (warned.clone(), GemConfirmButtonKind::Confirm, GemButtonState::Disabled, None),
            (warned.refreshed().failed(GemConfirmError::Offline), GemConfirmButtonKind::Retry, GemButtonState::Enabled, Some(GemConfirmAction::Load)),
        ] {
            assert_eq!(session.action(), action, "{:?}", session.phase);
            assert_eq!(
                session.button(),
                GemConfirmButton {
                    kind,
                    state,
                    icon: GemKeystoreAuthentication::None,
                },
                "{:?}",
                session.phase
            );
        }
    }

    #[test]
    fn test_a_tap_reserves_the_amounts_it_saw() {
        let mut session = ConfirmSession::mock_ready();
        let unpriced = ConfirmSession::mock().loaded(ConfirmState::preloaded(GemConfirmLoad::mock()));

        assert_eq!(kind(&unpriced.tapped()), Kind::Ready, "nothing to send without a fee");
        assert!(!session.on_prepare_submit(session.request.id + 1, &Wallet::mock(), None), "a tap on an older screen sends nothing");
        assert!(session.on_prepare_submit(session.request.id, &Wallet::mock(), None));
        let input = session.on_submit().unwrap();
        assert_eq!((input.value, input.network_fee), (1.into(), 1.into()));
        assert_eq!(input.wallet.id, Wallet::mock().id);
        assert!(session.on_submit().is_none(), "a send is submitted once");
    }

    #[test]
    fn test_the_fee_row_waits_for_the_load_and_gives_up_on_failure() {
        let ready = ConfirmSession::mock_ready();
        let unavailable = GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() };

        assert_eq!(ConfirmSession::mock().preloaded(GemConfirmLoad::mock()).fee_value(), GemConfirmFeeValue::Loading);
        for session in [ready.clone(), ready.tapped(), ConfirmSession::mock_submitting().send_result(Err(GemConfirmError::Offline))] {
            assert_eq!(
                session.fee_value(),
                GemConfirmFeeValue::Ready {
                    text: GemConfirmFee::mock().formatted.text(),
                }
            );
        }
        assert_eq!(ready.refreshed().failed(GemConfirmError::Offline).fee_value(), unavailable);
        assert_eq!(ConfirmSession::mock().loaded(ConfirmState::preloaded(GemConfirmLoad::mock())).fee_value(), unavailable, "a load without a fee has none to show");
    }

    #[test]
    fn test_the_fee_row_shows_the_fee_amount_only_when_a_balance_problem_includes_the_fee() {
        let eth = Asset::mock_eth();
        let priced = fee_amount(&eth, &1_000_000_000_000_000u64.into(), Some(2000.0), Currency::USD);
        let fiat = priced.fiat.clone().unwrap();
        let state = |amount: Result<TransferAmount, GemConfirmError>| ConfirmState {
            transaction: Some(ConfirmTransaction {
                fee: GemConfirmFee {
                    formatted: priced.clone(),
                    ..GemConfirmFee::mock()
                },
                amount,
                ..ConfirmTransaction::mock()
            }),
            ..ConfirmState::mock()
        };
        let row = |state: ConfirmState| ConfirmSession::mock().loaded(state).fee_value();
        let text = |value: GemFormattedNumber, extra: Option<GemLocalizedText>| GemConfirmFeeValue::Ready { text: GemFeeText { value, extra } };
        let picker = GemConfirmLoad {
            fee_assets: vec![GemFeeAsset::mock(Asset::mock_btc())],
            ..GemConfirmLoad::mock()
        };

        assert_eq!(row(state(Ok(TransferAmount::mock()))), text(fiat.clone(), None), "a fee reads in the user's currency only");
        assert_eq!(
            row(state(Err(GemConfirmError::mock_insufficient_balance(eth.clone())))),
            text(priced.amount.clone(), Some(GemLocalizedText::Number { number: fiat.clone() })),
            "a shortfall in the asset that pays the fee shows the fee amount the user has to cover"
        );
        assert_eq!(
            row(state(Err(GemConfirmError::mock_insufficient_balance(Asset::mock_ethereum_usdc())))),
            text(fiat.clone(), None),
            "a token shortfall does not involve the fee"
        );
        assert_eq!(
            row(ConfirmState {
                load: picker.clone(),
                ..state(Ok(TransferAmount::mock()))
            }),
            text(fiat, Some(GemLocalizedText::Text { text: eth.symbol })),
            "a fee paid in a picked asset names that asset"
        );
        assert_eq!(
            row(ConfirmState { load: picker, ..ConfirmState::mock() }),
            text(GemConfirmFee::mock().formatted.amount, None),
            "a fee without a price shows its amount, which already names the asset"
        );
    }
}
