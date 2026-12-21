use primitives::{AssetId, PaymentLink};

use crate::models::button::GemButtonState;
use crate::models::placeholder::EMPTY_VALUE;
use crate::services::assets::model::GemFeeText;
use crate::services::transfer::GemTransferData;
use crate::services::wallet::GemKeystoreAuthentication;

use super::error::{GemConfirmError, GemConfirmErrorSheet};
use super::model::{
    ConfirmPhase, ConfirmRequest, ConfirmSession, ConfirmState, GemConfirmAction, GemConfirmButton, GemConfirmButtonKind, GemConfirmFeeSelection, GemConfirmFeeValue, GemConfirmLoad, GemConfirmLoadOptions, GemConfirmPhase, GemSubmitOutcome,
    GemSubmitResult, GemTransferAmountResult, SendPlan,
};
use super::rules::asset_pick_needs_reload;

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

    pub(super) fn is_loading(&self) -> bool {
        match self.phase {
            ConfirmPhase::Loading => true,
            ConfirmPhase::Ready { .. } | ConfirmPhase::Failed { .. } | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => false,
        }
    }

    pub(super) fn loading(&self, revision: u64) -> Option<&ConfirmRequest> {
        (self.is_loading() && self.request.id == revision).then_some(&self.request)
    }

    pub(super) fn transfer_to_preload(&self, revision: u64) -> Option<&GemTransferData> {
        (self.loading(revision).is_some() && self.state.is_none() && self.payment_pick().is_none()).then_some(&self.transfer)
    }

    pub(super) fn payment_pick(&self) -> Option<(PaymentLink, AssetId)> {
        let invoice = self.transfer.input_type.get_payment_invoice()?;
        let current = self.transfer.input_asset().id;
        let picked = self.request.options.asset_id.clone().or_else(|| invoice.verification.as_ref().map(|_| current.clone()))?;
        asset_pick_needs_reload(&current, &picked, invoice.verification.as_ref()).then(|| (invoice.link.clone(), picked))
    }

    pub(super) fn phase(&self) -> GemConfirmPhase {
        match &self.phase {
            ConfirmPhase::Loading => GemConfirmPhase::Loading,
            ConfirmPhase::Ready { .. } => GemConfirmPhase::Ready,
            ConfirmPhase::Failed { .. } => GemConfirmPhase::Failed,
            ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting => GemConfirmPhase::Sending,
            ConfirmPhase::Sent => GemConfirmPhase::Sent,
        }
    }

    pub(super) fn send_started(&self) -> bool {
        match self.phase {
            ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => true,
            ConfirmPhase::Loading | ConfirmPhase::Ready { .. } | ConfirmPhase::Failed { .. } => false,
        }
    }

    pub(super) fn load_error(&self) -> Option<&GemConfirmError> {
        match &self.phase {
            ConfirmPhase::Ready { .. } => self.amount_error(),
            ConfirmPhase::Failed { error } => Some(error),
            ConfirmPhase::Loading | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => None,
        }
    }

    pub(super) fn sheet(&self) -> Option<GemConfirmErrorSheet> {
        self.load_error()?.sheet().filter(|sheet| self.shown_sheet.as_ref() != Some(sheet))
    }

    fn amount_error(&self) -> Option<&GemConfirmError> {
        match &self.load()?.fee.as_ref()?.amount {
            GemTransferAmountResult::Error { error } => Some(error),
            GemTransferAmountResult::Amount { .. } => None,
        }
    }

    fn shown_error(&self) -> Option<&GemConfirmError> {
        match &self.phase {
            ConfirmPhase::Ready { send_error: Some(error) } => Some(error),
            ConfirmPhase::Ready { send_error: None } | ConfirmPhase::Failed { .. } => self.load_error(),
            ConfirmPhase::Loading | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => None,
        }
    }

    fn send_plan(&self) -> Option<SendPlan> {
        match self.phase {
            ConfirmPhase::Ready { .. } => self.state.as_ref()?.send_plan(),
            ConfirmPhase::Loading | ConfirmPhase::Failed { .. } | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => None,
        }
    }

    fn fee_text(&self, load: &GemConfirmLoad) -> Option<GemFeeText> {
        let fee = &load.fee.as_ref()?.formatted;
        let includes_network_fee = self.shown_error().is_some_and(|error| error.includes_network_fee(&load.fee_asset.id));
        Some(match (includes_network_fee, load.shows_fee_assets()) {
            (true, _) => fee.text_with_amount(),
            (false, true) => fee.text_with_symbol(&load.fee_asset.symbol),
            (false, false) => fee.text(),
        })
    }

    fn start_load(&mut self, options: GemConfirmLoadOptions) {
        match self.phase {
            ConfirmPhase::Loading | ConfirmPhase::Ready { .. } => {}
            ConfirmPhase::Failed { .. } => self.shown_sheet = None,
            ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => return,
        }
        self.request = self.request.next(options);
        self.phase = ConfirmPhase::Loading;
    }

    fn change_options(&mut self, change: impl FnOnce(&GemConfirmLoadOptions) -> GemConfirmLoadOptions) {
        let options = change(&self.request.options);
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
        match &self.phase {
            ConfirmPhase::Loading | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting => button(GemConfirmButtonKind::Confirm, GemButtonState::Loading),
            ConfirmPhase::Failed { error } if error.is_account_missing() => button(GemConfirmButtonKind::AccountMissing, GemButtonState::Disabled),
            ConfirmPhase::Failed { error } if !error.can_retry() => button(GemConfirmButtonKind::Confirm, GemButtonState::Disabled),
            ConfirmPhase::Failed { .. } => button(GemConfirmButtonKind::Retry, GemButtonState::Enabled),
            ConfirmPhase::Ready { .. } => match self.send_plan() {
                Some(_) => button(GemConfirmButtonKind::Confirm, GemButtonState::Enabled),
                None => button(GemConfirmButtonKind::Confirm, GemButtonState::Disabled),
            },
            ConfirmPhase::Sent => button(GemConfirmButtonKind::Confirm, GemButtonState::Disabled),
        }
    }

    pub(super) fn fee_value(&self) -> GemConfirmFeeValue {
        let unavailable = || GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() };
        match self.phase {
            ConfirmPhase::Loading => GemConfirmFeeValue::Loading,
            ConfirmPhase::Failed { .. } => unavailable(),
            ConfirmPhase::Ready { .. } | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => match self.load().and_then(|load| self.fee_text(load)) {
                Some(text) => GemConfirmFeeValue::Ready { text },
                None => unavailable(),
            },
        }
    }

    pub(super) fn action(&self) -> Option<GemConfirmAction> {
        match &self.phase {
            ConfirmPhase::Loading | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => None,
            ConfirmPhase::Failed { error } => error.can_retry().then_some(GemConfirmAction::Load),
            ConfirmPhase::Ready { .. } => self.send_plan().map(|_| GemConfirmAction::Execute),
        }
    }

    pub(super) fn on_reload(&mut self) {
        self.start_load(self.request.options.clone());
    }

    pub(super) fn on_refresh(&mut self) {
        match self.phase {
            ConfirmPhase::Ready { .. } if self.transfer.verification().is_none() => self.on_reload(),
            ConfirmPhase::Ready { .. } | ConfirmPhase::Loading | ConfirmPhase::Failed { .. } | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => {}
        }
    }

    pub(super) fn on_fee_selection(&mut self, selection: GemConfirmFeeSelection) {
        self.change_options(|options| options.on_fee_selection(selection));
    }

    pub(super) fn on_fee_asset(&mut self, asset_id: AssetId) {
        let loaded = self.load().map(|load| load.fee_asset.id.clone());
        self.change_options(|options| options.on_fee_asset(asset_id, loaded));
    }

    pub(super) fn on_payment_asset(&mut self, asset_id: AssetId) {
        if self.transfer.input_type.get_payment_invoice().is_none() {
            return;
        }
        let transfer = self.transfer.clone();
        self.change_options(|options| options.on_payment_asset(asset_id, &transfer));
    }

    pub(super) fn on_preloaded(&mut self, revision: u64, load: GemConfirmLoad) {
        if self.loading(revision).is_some() && self.state.is_none() {
            self.transfer = load.transfer.clone();
            self.state = Some(ConfirmState::preloaded(load));
        }
    }

    pub(super) fn on_loaded(&mut self, request: ConfirmRequest, state: ConfirmState) {
        if self.loading(request.id).is_some() {
            self.request = request;
            self.transfer = state.load.transfer.clone();
            self.state = Some(state);
            self.settle(ConfirmPhase::Ready { send_error: None });
        }
    }

    pub(super) fn on_load_failed(&mut self, revision: u64, error: GemConfirmError) {
        if self.loading(revision).is_some() {
            self.settle(ConfirmPhase::Failed { error });
        }
    }

    pub(super) fn on_payment_failed(&mut self, revision: u64, transfer: GemTransferData, error: GemConfirmError) {
        if self.loading(revision).is_some() {
            self.transfer = transfer;
            self.state = None;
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

    pub(super) fn on_send_started(&mut self, revision: u64) -> bool {
        match self.send_plan().filter(|_| self.request.id == revision) {
            Some(plan) => {
                self.phase = ConfirmPhase::Sending { plan: Box::new(plan) };
                true
            }
            None => false,
        }
    }

    pub(super) fn on_submit(&mut self) -> Option<SendPlan> {
        match std::mem::replace(&mut self.phase, ConfirmPhase::Submitting) {
            ConfirmPhase::Sending { plan } => Some(*plan),
            phase @ (ConfirmPhase::Loading | ConfirmPhase::Ready { .. } | ConfirmPhase::Failed { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent) => {
                self.phase = phase;
                None
            }
        }
    }

    pub(super) fn on_send_cancelled(&mut self) {
        match self.phase {
            ConfirmPhase::Sending { .. } => self.phase = ConfirmPhase::Ready { send_error: None },
            ConfirmPhase::Loading | ConfirmPhase::Ready { .. } | ConfirmPhase::Failed { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => {}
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
                    GemSubmitOutcome::Done { .. } | GemSubmitOutcome::Partial { .. } => ConfirmPhase::Sent,
                    GemSubmitOutcome::Failed { error } => ConfirmPhase::Ready { send_error: Some(error.clone()) },
                    GemSubmitOutcome::Cancelled | GemSubmitOutcome::Skipped => ConfirmPhase::Ready { send_error: None },
                }
            }
            ConfirmPhase::Loading | ConfirmPhase::Ready { .. } | ConfirmPhase::Failed { .. } | ConfirmPhase::Sending { .. } | ConfirmPhase::Sent => {}
        }
        outcome
    }
}

#[cfg(test)]
mod tests {
    use primitives::{Asset, Chain, FeePriority, PaymentInvoice, PaymentQuote, PaymentVerification, TransactionInputType, TransferAmount, TransferDataExtra};

    use super::super::model::{GemConfirmData, GemConfirmFee, GemConfirmSimulation, GemConfirmSimulationState, GemFeeAsset};
    use super::super::rules::fee_asset_row;
    use super::super::testkit::ConfirmSteps;
    use super::*;
    use crate::formatted_number::GemFormattedNumber;
    use crate::services::assets::rules::fee_amount;
    use crate::services::balance::{GemAssetBalance, GemBalanceRequirement};
    use crate::services::localization::GemLocalizedText;
    use primitives::currency::Currency;

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Kind {
        Loading,
        Ready,
        Failed,
        Sending,
        Submitting,
        Sent,
    }

    #[derive(Debug, PartialEq)]
    struct Observed {
        kind: Kind,
        request: ConfirmRequest,
        asset_id: AssetId,
        fee: bool,
        confirm_data: bool,
        send_error: Option<GemConfirmError>,
        error: Option<GemConfirmError>,
        shown_sheet: Option<GemConfirmErrorSheet>,
    }

    fn kind(session: &ConfirmSession) -> Kind {
        match session.phase {
            ConfirmPhase::Loading => Kind::Loading,
            ConfirmPhase::Ready { .. } => Kind::Ready,
            ConfirmPhase::Failed { .. } => Kind::Failed,
            ConfirmPhase::Sending { .. } => Kind::Sending,
            ConfirmPhase::Submitting => Kind::Submitting,
            ConfirmPhase::Sent => Kind::Sent,
        }
    }

    fn observed(session: &ConfirmSession) -> Observed {
        let (send_error, error) = match &session.phase {
            ConfirmPhase::Ready { send_error } => (send_error.clone(), None),
            ConfirmPhase::Failed { error } => (None, Some(error.clone())),
            ConfirmPhase::Loading | ConfirmPhase::Sending { .. } | ConfirmPhase::Submitting | ConfirmPhase::Sent => (None, None),
        };
        Observed {
            kind: kind(session),
            request: session.request.clone(),
            asset_id: session.transfer.input_asset().id,
            fee: session.load().is_some_and(|load| load.fee.is_some()),
            confirm_data: session.state.as_ref().is_some_and(|state| state.prepared.is_some()),
            send_error,
            error,
            shown_sheet: session.shown_sheet.clone(),
        }
    }

    fn loadable() -> GemConfirmLoad {
        GemConfirmLoad::mock_with_fee()
    }

    fn state(load: GemConfirmLoad) -> ConfirmState {
        ConfirmState::mock(load)
    }

    fn loading() -> ConfirmSession {
        ConfirmSession::new(&GemTransferData::mock(TransactionInputType::Transfer { asset: Asset::mock_eth() }))
    }

    fn answered(session: &ConfirmSession, load: GemConfirmLoad) -> ConfirmSession {
        session.with(|session| session.on_loaded(session.request.clone(), state(load)))
    }

    fn failed(session: &ConfirmSession, error: GemConfirmError) -> ConfirmSession {
        session.with(|session| session.on_load_failed(session.request.id, error))
    }

    fn preloaded(session: &ConfirmSession, load: GemConfirmLoad) -> ConfirmSession {
        session.with(|session| session.on_preloaded(session.request.id, load))
    }

    fn ready() -> ConfirmSession {
        answered(&loading(), loadable())
    }

    fn submitting() -> ConfirmSession {
        ready().tapped().submitted()
    }

    fn sent() -> GemSubmitResult {
        GemSubmitResult::Sent {
            hashes: vec!["hash".to_string()],
            message: None,
        }
    }

    fn partial() -> GemConfirmError {
        GemConfirmError::PartialBroadcast {
            hashes: vec!["accepted-transaction".to_string()],
            msg: "rejected".to_string(),
        }
    }

    fn payment(verification: Option<PaymentVerification>) -> ConfirmSession {
        let invoice = PaymentInvoice {
            quotes: vec![PaymentQuote::mock(Asset::mock_eth().id), PaymentQuote::mock(Asset::mock_ethereum_usdc().id)],
            verification,
            ..PaymentInvoice::mock()
        };
        ConfirmSession::new(&GemTransferData::mock(TransactionInputType::Payment {
            asset: Asset::mock_eth(),
            invoice,
            extra: TransferDataExtra::mock(),
        }))
    }

    #[test]
    fn test_every_phase_answers_every_event() {
        #[derive(Debug, Clone, Copy)]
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
        let stale = ConfirmRequest { id: 0, ..ConfirmRequest::mock() };
        let apply = |session: &ConfirmSession, event: Event| match event {
            Event::Reload => session.reloaded(),
            Event::Refresh => session.refreshed(),
            Event::FeeChanged => session.fee(FeePriority::Fast),
            Event::OwnAnswer => answered(session, loadable()),
            Event::StaleAnswer => session.with(|session| session.on_loaded(stale.clone(), state(loadable()))),
            Event::OwnFailure => failed(session, GemConfirmError::Offline),
            Event::StaleFailure => session.with(|session| session.on_load_failed(0, GemConfirmError::Offline)),
            Event::OwnPreload => preloaded(session, loadable()),
            Event::StalePreload => session.with(|session| session.on_preloaded(0, loadable())),
            Event::SheetShown => session.sheet_acknowledged(),
            Event::SendStarted => session.tapped(),
            Event::StaleSendStarted => session.with(|session| {
                session.on_send_started(0);
            }),
            Event::SendCancelled => session.cancelled(),
            Event::Submit => session.submitted(),
            Event::SendSucceeded => session.send_result(Ok(sent())),
            Event::SendFailed => session.send_result(Err(GemConfirmError::Offline)),
            Event::SendAborted => session.send_result(Err(GemConfirmError::Cancelled)),
            Event::SendPartlyFailed => session.send_result(Err(partial())),
        };
        let phases = [
            (Kind::Loading, loading()),
            (Kind::Ready, ready()),
            (Kind::Failed, failed(&loading(), GemConfirmError::Offline)),
            (Kind::Sending, ready().tapped()),
            (Kind::Submitting, submitting()),
            (Kind::Sent, submitting().send_result(Err(partial()))),
        ];
        let expected = |phase: Kind, event: Event| match (phase, event) {
            (Kind::Loading, Event::OwnAnswer) => Kind::Ready,
            (Kind::Loading, Event::OwnFailure) => Kind::Failed,
            (
                Kind::Loading,
                Event::Reload
                | Event::Refresh
                | Event::FeeChanged
                | Event::StaleAnswer
                | Event::StaleFailure
                | Event::OwnPreload
                | Event::StalePreload
                | Event::SheetShown
                | Event::SendStarted
                | Event::StaleSendStarted
                | Event::SendCancelled
                | Event::Submit
                | Event::SendSucceeded
                | Event::SendFailed
                | Event::SendAborted
                | Event::SendPartlyFailed,
            ) => Kind::Loading,
            (Kind::Ready, Event::Reload | Event::Refresh | Event::FeeChanged) => Kind::Loading,
            (Kind::Ready, Event::SendStarted) => Kind::Sending,
            (
                Kind::Ready,
                Event::OwnAnswer
                | Event::StaleAnswer
                | Event::OwnFailure
                | Event::StaleFailure
                | Event::OwnPreload
                | Event::StalePreload
                | Event::SheetShown
                | Event::StaleSendStarted
                | Event::SendCancelled
                | Event::Submit
                | Event::SendSucceeded
                | Event::SendFailed
                | Event::SendAborted
                | Event::SendPartlyFailed,
            ) => Kind::Ready,
            (Kind::Failed, Event::Reload | Event::FeeChanged) => Kind::Loading,
            (
                Kind::Failed,
                Event::Refresh
                | Event::OwnAnswer
                | Event::StaleAnswer
                | Event::OwnFailure
                | Event::StaleFailure
                | Event::OwnPreload
                | Event::StalePreload
                | Event::SheetShown
                | Event::SendStarted
                | Event::StaleSendStarted
                | Event::SendCancelled
                | Event::Submit
                | Event::SendSucceeded
                | Event::SendFailed
                | Event::SendAborted
                | Event::SendPartlyFailed,
            ) => Kind::Failed,
            (Kind::Sending, Event::SendCancelled) => Kind::Ready,
            (Kind::Sending, Event::Submit) => Kind::Submitting,
            (
                Kind::Sending,
                Event::Reload
                | Event::Refresh
                | Event::FeeChanged
                | Event::OwnAnswer
                | Event::StaleAnswer
                | Event::OwnFailure
                | Event::StaleFailure
                | Event::OwnPreload
                | Event::StalePreload
                | Event::SheetShown
                | Event::SendStarted
                | Event::StaleSendStarted
                | Event::SendSucceeded
                | Event::SendFailed
                | Event::SendAborted
                | Event::SendPartlyFailed,
            ) => Kind::Sending,
            (Kind::Submitting, Event::SendFailed | Event::SendAborted) => Kind::Ready,
            (Kind::Submitting, Event::SendSucceeded | Event::SendPartlyFailed) => Kind::Sent,
            (
                Kind::Submitting,
                Event::Reload
                | Event::Refresh
                | Event::FeeChanged
                | Event::OwnAnswer
                | Event::StaleAnswer
                | Event::OwnFailure
                | Event::StaleFailure
                | Event::OwnPreload
                | Event::StalePreload
                | Event::SheetShown
                | Event::SendStarted
                | Event::StaleSendStarted
                | Event::SendCancelled
                | Event::Submit,
            ) => Kind::Submitting,
            (
                Kind::Sent,
                Event::Reload
                | Event::Refresh
                | Event::FeeChanged
                | Event::OwnAnswer
                | Event::StaleAnswer
                | Event::OwnFailure
                | Event::StaleFailure
                | Event::OwnPreload
                | Event::StalePreload
                | Event::SheetShown
                | Event::SendStarted
                | Event::StaleSendStarted
                | Event::SendCancelled
                | Event::Submit
                | Event::SendSucceeded
                | Event::SendFailed
                | Event::SendAborted
                | Event::SendPartlyFailed,
            ) => Kind::Sent,
        };
        let changes_in_place = |phase: Kind, event: Event| match (phase, event) {
            (Kind::Loading, Event::Reload | Event::FeeChanged | Event::OwnPreload) => true,
            (
                Kind::Loading | Kind::Ready | Kind::Failed | Kind::Sending | Kind::Submitting | Kind::Sent,
                Event::Reload
                | Event::Refresh
                | Event::FeeChanged
                | Event::OwnAnswer
                | Event::StaleAnswer
                | Event::OwnFailure
                | Event::StaleFailure
                | Event::OwnPreload
                | Event::StalePreload
                | Event::SheetShown
                | Event::SendStarted
                | Event::StaleSendStarted
                | Event::SendCancelled
                | Event::Submit
                | Event::SendSucceeded
                | Event::SendFailed
                | Event::SendAborted
                | Event::SendPartlyFailed,
            ) => false,
        };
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
                    assert_eq!(observed(&after), observed(&session), "{phase:?} × {event:?} leaves the session as it was");
                }
            }
        }
    }

    #[test]
    fn test_a_new_load_is_a_new_request() {
        let ready = ready();

        assert_eq!(ready.refreshed().request.id, ready.request.id + 1, "a refresh with the same options is still a new request");
        assert_eq!(ready.reloaded().reloaded().request.id, ready.request.id + 2);
        assert_eq!(ready.fee(FeePriority::Normal).request, ready.request, "the fee already loaded is not a change");

        let fast = ready.fee(FeePriority::Fast);
        let back = fast.fee(FeePriority::Normal);
        assert_eq!(back.request.options, ready.request.options);
        assert_eq!(
            kind(&back.with(|session| session.on_loaded(fast.request.clone(), state(loadable())))),
            Kind::Loading,
            "an answer for the same options asked earlier is not the answer to the latest request"
        );
    }

    #[test]
    fn test_a_preload_fills_the_screen_until_the_first_load() {
        let preload = GemConfirmLoad::mock();
        let shown = preloaded(&loading(), preload.clone());

        assert!(shown.load().is_some());
        assert_eq!(kind(&shown), Kind::Loading);
        assert!(preloaded(&ready().refreshed(), preload.clone()).load().and_then(|load| load.fee.as_ref()).is_some(), "a reload keeps the load it shows");
        assert!(preloaded(&ready(), preload.clone()).load().and_then(|load| load.fee.as_ref()).is_some(), "a ready screen is past its preload");
        assert!(
            loading().with(|session| session.on_preloaded(session.request.id + 1, preload)).state.is_none(),
            "a preload for another request is not this screen's"
        );
    }

    #[test]
    fn test_only_a_screen_with_nothing_to_show_preloads_its_own_transfer() {
        let session = loading();
        let revision = session.request.id;
        let waiting = payment(Some(PaymentVerification { url: "https://verify".to_string() }));

        assert!(session.transfer_to_preload(revision).is_some());
        assert!(session.transfer_to_preload(revision + 1).is_none(), "another request");
        assert!(preloaded(&session, GemConfirmLoad::mock()).transfer_to_preload(revision).is_none(), "already shows a load");
        assert!(ready().transfer_to_preload(ready().request.id).is_none(), "not loading");
        assert!(waiting.transfer_to_preload(waiting.request.id).is_none(), "a payment pick loads its own transfer");
    }

    #[test]
    fn test_the_answer_carries_the_fee_asset_the_next_request_starts_from() {
        let started = loading();
        let held = ConfirmRequest {
            options: GemConfirmLoadOptions {
                fee_asset_id: Some(Asset::mock_ethereum_usdc().id),
                ..started.request.options.clone()
            },
            ..started.request.clone()
        };
        let shown = started.with(|session| session.on_loaded(held.clone(), state(loadable())));

        assert_eq!(shown.request, held);
        assert_eq!(shown.refreshed().request.options, held.options, "a refresh asks with the held fee asset");
    }

    #[test]
    fn test_only_a_payment_takes_a_payment_asset() {
        assert_eq!(ready().paid_with(Asset::mock_ethereum_usdc().id).request, ready().request);

        let picked = payment(None).paid_with(Asset::mock_ethereum_usdc().id);
        assert_eq!(picked.payment_pick(), Some((PaymentInvoice::mock().link, Asset::mock_ethereum_usdc().id)));
        assert_eq!(payment(None).paid_with(Asset::mock_eth().id).payment_pick(), None, "the asset already shown needs no new quote");
    }

    #[test]
    fn test_a_payment_that_waits_for_verification_is_quoted_again_on_every_load() {
        let waiting = payment(Some(PaymentVerification { url: "https://verify".to_string() }));

        assert_eq!(waiting.payment_pick(), Some((PaymentInvoice::mock().link, Asset::mock_eth().id)));
        assert_eq!(payment(None).payment_pick(), None);
    }

    #[test]
    fn test_a_payment_that_waits_for_verification_is_not_quoted_again_on_the_timer() {
        let waiting = payment(Some(PaymentVerification { url: "https://verify".to_string() })).with(|session| session.settle(ConfirmPhase::Ready { send_error: None }));

        assert_eq!(waiting.refreshed().request, waiting.request, "each quote replaces the payment options the form is filling in");
        assert_ne!(waiting.reloaded().request, waiting.request);
    }

    #[test]
    fn test_a_payment_asset_that_fails_to_load_shows_its_transfer_without_the_old_load() {
        let shown = GemConfirmLoad {
            transfer: payment(None).transfer,
            ..loadable()
        };
        let picking = answered(&payment(None), shown).paid_with(Asset::mock_ethereum_usdc().id);
        let picked = GemTransferData::mock(TransactionInputType::Payment {
            asset: Asset::mock_ethereum_usdc(),
            invoice: PaymentInvoice::mock(),
            extra: TransferDataExtra::mock(),
        });
        let failed = picking.with(|session| session.on_payment_failed(session.request.id, picked.clone(), GemConfirmError::Offline));

        assert_eq!(kind(&failed), Kind::Failed);
        assert_eq!(failed.transfer.input_asset().id, picked.input_asset().id);
        assert!(failed.load().is_none(), "the amounts of the old asset are not shown under the new one");
        assert_eq!(failed.reloaded().payment_pick(), None, "a retry loads the asset that failed");
        assert_eq!(
            failed.paid_with(Asset::mock_eth().id).payment_pick(),
            Some((PaymentInvoice::mock().link, Asset::mock_eth().id)),
            "another pick is loaded for its own asset, never preloaded from the one that failed"
        );
    }

    #[test]
    fn test_a_load_error_with_an_info_sheet_offers_it_until_it_is_shown() {
        let malicious = failed(&loading(), GemConfirmError::ScanMalicious);

        assert_eq!(loading().sheet(), None);
        assert_eq!(malicious.sheet(), Some(GemConfirmErrorSheet::Malicious));
        assert_eq!(malicious.sheet_acknowledged().sheet(), None, "a shown sheet stays closed");
        assert_eq!(malicious.sheet_acknowledged().refreshed().sheet(), None, "the timer does not reopen it");
        assert_eq!(
            malicious.with(|session| session.on_sheet_shown(session.request.id + 1)).sheet(),
            Some(GemConfirmErrorSheet::Malicious),
            "an acknowledgement for another revision is not this sheet's"
        );
        assert_eq!(failed(&loading(), GemConfirmError::Load { msg: "offline".into() }).sheet(), None);
        assert_eq!(submitting().send_result(Err(GemConfirmError::ScanMalicious)).sheet(), None, "a send error stays in its row");
    }

    #[test]
    fn test_a_sheet_not_yet_shown_survives_a_refresh() {
        let problem = GemConfirmLoad {
            fee: Some(GemConfirmFee::mock(GemTransferAmountResult::Error {
                error: GemConfirmError::InsufficientBalance {
                    asset: Asset::mock_eth(),
                    requirement: GemBalanceRequirement::new(10u64.into(), 0u64.into()),
                },
            })),
            ..GemConfirmLoad::mock()
        };
        let unseen = answered(&loading(), problem.clone());

        assert_eq!(answered(&unseen.refreshed(), problem).sheet(), Some(GemConfirmErrorSheet::BalanceRequired));
    }

    #[test]
    fn test_a_refresh_that_finds_the_same_problem_leaves_its_sheet_closed() {
        let network_fee_missing = |required: u64| GemConfirmError::InsufficientNetworkFee {
            asset: Asset::mock_eth(),
            requirement: Some(GemBalanceRequirement::new(required.into(), 0u64.into())),
        };
        let problem = |error: GemConfirmError| GemConfirmLoad {
            fee: Some(GemConfirmFee::mock(GemTransferAmountResult::Error { error })),
            ..GemConfirmLoad::mock()
        };
        let shown = answered(&loading(), problem(network_fee_missing(21_000))).sheet_acknowledged();

        let refreshed = answered(&shown.refreshed(), problem(network_fee_missing(42_000)));
        assert_eq!(refreshed.sheet(), None, "a new fee changes the amounts, not the problem");
        let fee_changed = shown.refreshed().fee(FeePriority::Fast);
        assert_eq!(answered(&fee_changed, problem(network_fee_missing(42_000))).sheet(), None, "a fee change during a refresh is still a refresh");

        let balance_missing = GemConfirmError::InsufficientBalance {
            asset: Asset::mock_eth(),
            requirement: GemBalanceRequirement::new(10u64.into(), 0u64.into()),
        };
        assert!(answered(&refreshed.refreshed(), problem(balance_missing)).sheet().is_some(), "a different problem opens its own sheet");

        let resolved = answered(&refreshed.refreshed(), loadable());
        assert!(
            answered(&resolved.refreshed(), problem(network_fee_missing(21_000))).sheet().is_some(),
            "a problem that comes back after a load without it opens again"
        );
    }

    #[test]
    fn test_retry_opens_the_sheet_of_a_problem_that_is_still_there() {
        let memo_required = || GemConfirmError::ScanMemoRequired { symbol: "XRP".to_string() };
        let shown = failed(&loading(), memo_required()).sheet_acknowledged();

        assert_eq!(shown.sheet(), None);
        assert!(failed(&shown.reloaded(), memo_required()).sheet().is_some());
    }

    #[test]
    fn test_only_a_ready_screen_refreshes_on_the_timer() {
        assert_eq!(loading().refreshed().request, loading().request);
        assert_ne!(ready().refreshed().request, ready().request);
        assert_eq!(ready().tapped().refreshed().request, ready().request);
    }

    #[test]
    fn test_a_missing_account_offers_no_retry() {
        let missing = failed(&loading(), GemConfirmError::AccountMissing { chain: Chain::Tron });

        assert_eq!(
            missing.button(),
            GemConfirmButton {
                kind: GemConfirmButtonKind::AccountMissing,
                state: GemButtonState::Disabled,
                icon: GemKeystoreAuthentication::None,
            }
        );
        assert_eq!(missing.action(), None);
        assert_eq!(failed(&loading(), GemConfirmError::Offline).action(), Some(GemConfirmAction::Load));
    }

    #[test]
    fn test_a_flagged_transaction_offers_no_retry() {
        for error in [GemConfirmError::ScanMalicious, GemConfirmError::ScanSuspiciousAsset] {
            let flagged = failed(&loading(), error);

            assert_eq!(
                flagged.button(),
                GemConfirmButton {
                    kind: GemConfirmButtonKind::Confirm,
                    state: GemButtonState::Disabled,
                    icon: GemKeystoreAuthentication::None,
                }
            );
            assert_eq!(flagged.action(), None);
            assert!(flagged.sheet().is_some());
        }
    }

    #[test]
    fn test_confirm_button_follows_the_phase_and_the_send_plan() {
        let button = |kind, state| GemConfirmButton {
            kind,
            state,
            icon: GemKeystoreAuthentication::None,
        };
        let critical = GemConfirmLoad {
            simulation: GemConfirmSimulationState {
                simulation: Some(GemConfirmSimulation {
                    primary_fields: vec![],
                    secondary_fields: vec![],
                    header: None,
                    balance_changes: vec![],
                    has_critical_warning: true,
                }),
                ..GemConfirmSimulationState::mock()
            },
            ..loadable()
        };
        let amount_failed = GemConfirmLoad {
            fee: Some(GemConfirmFee::mock(GemTransferAmountResult::Error {
                error: GemConfirmError::Load { msg: "down".to_string() },
            })),
            ..GemConfirmLoad::mock()
        };

        assert_eq!(loading().button(), button(GemConfirmButtonKind::Confirm, GemButtonState::Loading));
        assert_eq!(ready().tapped().button(), button(GemConfirmButtonKind::Confirm, GemButtonState::Loading));
        assert_eq!(
            failed(&answered(&loading(), critical.clone()).refreshed(), GemConfirmError::Offline).button(),
            button(GemConfirmButtonKind::Retry, GemButtonState::Enabled)
        );
        assert_eq!(answered(&loading(), amount_failed).button(), button(GemConfirmButtonKind::Confirm, GemButtonState::Disabled));
        assert_eq!(answered(&loading(), critical.clone()).action(), None);
        assert_eq!(answered(&loading(), critical).button(), button(GemConfirmButtonKind::Confirm, GemButtonState::Disabled));
        assert_eq!(ready().button(), button(GemConfirmButtonKind::Confirm, GemButtonState::Enabled));
    }

    #[test]
    fn test_a_screen_without_a_fee_cannot_be_confirmed() {
        let waiting = answered(&loading(), GemConfirmLoad::mock());

        assert_eq!(waiting.fee_value(), GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() });
        assert_eq!(
            waiting.button(),
            GemConfirmButton {
                kind: GemConfirmButtonKind::Confirm,
                state: GemButtonState::Disabled,
                icon: GemKeystoreAuthentication::None,
            }
        );
        assert_eq!(waiting.action(), None);
        assert_eq!(kind(&waiting.tapped()), Kind::Ready, "nothing to send without a fee");
    }

    #[test]
    fn test_a_tap_reserves_the_plan_it_saw() {
        let mut session = ready();

        assert!(!session.on_send_started(session.request.id + 1), "a tap on an older screen sends nothing");
        assert!(session.on_send_started(session.request.id));
        let plan = session.on_submit().expect("the reserved plan");
        assert_eq!(GemTransferAmountResult::Amount { amount: plan.amount }, GemTransferAmountResult::mock());
        assert!(session.on_submit().is_none(), "a plan is sent once");
    }

    #[test]
    fn test_confirm_fee_row_waits_for_the_load_and_gives_up_on_failure() {
        let ready_fee = GemConfirmFeeValue::Ready {
            text: GemConfirmFee::mock(GemTransferAmountResult::mock()).formatted.text(),
        };

        assert_eq!(preloaded(&loading(), loadable()).fee_value(), GemConfirmFeeValue::Loading);
        assert_eq!(ready().fee_value(), ready_fee);
        assert_eq!(ready().tapped().fee_value(), ready_fee);
        assert_eq!(
            failed(&ready().refreshed(), GemConfirmError::Offline).fee_value(),
            GemConfirmFeeValue::Unavailable { text: EMPTY_VALUE.to_string() },
            "a fee the screen could not load reads as the placeholder both apps use"
        );
    }

    #[test]
    fn test_confirm_session_follows_the_load_and_send_outcomes() {
        let started = loading();
        assert_eq!(started.action(), None);

        let ready = answered(&started, loadable());
        assert_eq!(ready.load_error(), None);
        assert_eq!(ready.action(), Some(GemConfirmAction::Execute));

        let amount_failed = answered(
            &started,
            GemConfirmLoad {
                fee: Some(GemConfirmFee::mock(GemTransferAmountResult::Error {
                    error: GemConfirmError::Load { msg: "down".to_string() },
                })),
                ..GemConfirmLoad::mock()
            },
        );
        assert_eq!(kind(&amount_failed), Kind::Ready);
        assert_eq!(amount_failed.load_error(), Some(&GemConfirmError::Load { msg: "down".to_string() }));
        assert_eq!(amount_failed.action(), None, "an amount the wallet cannot cover is not retried by pressing the button");

        let load_failed = failed(&started, GemConfirmError::Load { msg: "down".to_string() });
        assert_eq!(kind(&load_failed), Kind::Failed);
        assert_eq!(load_failed.action(), Some(GemConfirmAction::Load));
        assert_eq!(load_failed.reloaded().load_error(), None);

        let sending = ready.tapped();
        assert_eq!(sending.action(), None);
        assert_eq!(kind(&sending.cancelled()), Kind::Ready);

        let send_failed = sending.submitted().send_result(Err(GemConfirmError::Broadcast { msg: "rejected".to_string() }));
        assert_eq!(kind(&send_failed), Kind::Ready, "a failed send returns to the loaded screen");
        assert_eq!(send_failed.load_error(), None, "a send error is not a load error");
        assert_eq!(send_failed.action(), Some(GemConfirmAction::Execute), "Confirm sends again without reloading");
        assert_eq!(send_failed.button().kind, GemConfirmButtonKind::Confirm);
        assert_eq!(send_failed.button().state, GemButtonState::Enabled);
        assert_eq!(load_failed.button().kind, GemConfirmButtonKind::Retry, "Try Again is for a failed load");
    }

    #[test]
    fn test_every_send_result_has_one_outcome() {
        let outcome = |result| submitting().send_result(result);

        assert_eq!(kind(&outcome(Ok(sent()))), Kind::Sent);
        assert_eq!(kind(&outcome(Err(partial()))), Kind::Sent);
        assert_eq!(observed(&outcome(Err(GemConfirmError::Cancelled))).send_error, None, "a cancelled sign-in is not an error");
        assert_eq!(observed(&outcome(Err(GemConfirmError::Offline))).send_error, Some(GemConfirmError::Offline));
        assert_eq!(observed(&ready().send_result(Ok(sent()))), observed(&ready()), "a result without a send in flight changes nothing");
    }

    #[test]
    fn test_confirm_fee_row_shows_the_fee_amount_only_when_a_balance_problem_includes_the_fee() {
        let eth = Asset::mock_eth();
        let priced = fee_amount(&eth, &num_bigint::BigInt::from(1_000_000_000_000_000u64), Some(2000.0), Currency::USD);
        let fiat = priced.fiat.clone().unwrap();
        let fee = |amount: GemTransferAmountResult| GemConfirmFee {
            formatted: priced.clone(),
            ..GemConfirmFee::mock(amount)
        };
        let short_of = |asset: Asset| GemTransferAmountResult::Error {
            error: GemConfirmError::InsufficientBalance {
                asset,
                requirement: GemBalanceRequirement::new(10u64.into(), 0u64.into()),
            },
        };
        let row = |load: GemConfirmLoad| answered(&loading(), load).fee_value();
        let load = |amount: GemTransferAmountResult| GemConfirmLoad {
            fee: Some(fee(amount)),
            ..GemConfirmLoad::mock()
        };
        let text = |value: GemFormattedNumber, extra: Option<GemLocalizedText>| GemConfirmFeeValue::Ready { text: GemFeeText { value, extra } };
        let btc = Asset::mock_btc();
        let picker = GemConfirmLoad {
            fee_assets: vec![GemFeeAsset {
                asset: btc.clone(),
                balance: GemAssetBalance::mock_with_available(1),
                price: None,
                row: fee_asset_row(&btc, &GemAssetBalance::mock_with_available(1), None, &Currency::USD),
            }],
            ..load(GemTransferAmountResult::mock())
        };

        assert_eq!(row(load(GemTransferAmountResult::mock())), text(fiat.clone(), None), "a fee reads in the user's currency only");
        assert_eq!(
            row(load(short_of(eth.clone()))),
            text(priced.amount.clone(), Some(GemLocalizedText::Number { number: fiat.clone() })),
            "a shortfall in the asset that pays the fee shows the fee amount the user has to cover"
        );
        assert_eq!(row(load(short_of(Asset::mock_ethereum_usdc()))), text(fiat.clone(), None), "a token shortfall does not involve the fee");
        assert_eq!(row(picker.clone()), text(fiat, Some(GemLocalizedText::Text { text: eth.symbol })), "a fee paid in a picked asset names that asset");
        assert_eq!(
            row(GemConfirmLoad {
                fee: Some(GemConfirmFee::mock(GemTransferAmountResult::mock())),
                ..picker
            }),
            text(GemConfirmFee::mock(GemTransferAmountResult::mock()).formatted.amount, None),
            "a fee without a price shows its amount, which already names the asset"
        );
    }

    #[test]
    fn test_a_failed_send_keeps_the_loaded_amount_and_fee() {
        let max_transfer = |fee: u64, value: u64| {
            let mut load = GemConfirmLoad::mock();
            load.metadata.asset_balance.available = 1_000_000u64.into();
            load.metadata.fee_asset_balance.available = 1_000_000u64.into();
            let mut data = GemConfirmData::mock(Chain::Ethereum, TransactionInputType::Transfer { asset: Asset::mock_eth() });
            data.input.transfer.use_max_amount = true;
            data.input.transfer.value = 1_000_000u64.into();
            data.fee.fee = fee.into();
            data.fee.fee_asset = load.fee_asset.id.clone();
            let amount = data.preload_amount(&load.metadata, &load.fee_asset);
            match &amount {
                GemTransferAmountResult::Amount { amount } => assert_eq!(
                    amount,
                    &TransferAmount {
                        value: value.into(),
                        network_fee: fee.into(),
                        is_max_amount: true,
                    }
                ),
                GemTransferAmountResult::Error { error } => panic!("unexpected max transfer error: {error}"),
            }
            load.fee = Some(GemConfirmFee::mock(amount));
            load
        };
        let ready = answered(&loading(), max_transfer(21_000, 979_000));
        let send_failed = ready.tapped().submitted().send_result(Err(GemConfirmError::Network { msg: "rejected".to_string() }));

        assert_eq!(send_failed.action(), Some(GemConfirmAction::Execute));
        assert_eq!(send_failed.button().kind, GemConfirmButtonKind::Confirm);
        assert_eq!(send_failed.fee_value(), ready.fee_value(), "the fee stays on screen");

        let refreshed = answered(&send_failed.refreshed(), max_transfer(42_000, 958_000));
        assert_eq!(refreshed.load_error(), None);
        assert_eq!(refreshed.action(), Some(GemConfirmAction::Execute));
    }

    #[test]
    fn test_a_failure_before_anything_is_sent_keeps_confirm_sending() {
        let errors = [
            GemConfirmError::Offline,
            GemConfirmError::Network { msg: "request timed out".to_string() },
            GemConfirmError::Broadcast { msg: "rejected".to_string() },
            GemConfirmError::Record { msg: "store unavailable".to_string() },
        ];
        for error in errors {
            assert_eq!(submitting().send_result(Err(error)).action(), Some(GemConfirmAction::Execute));
        }
    }

    #[test]
    fn test_a_confirm_that_sent_part_of_a_send_never_sends_again() {
        let sent = submitting().send_result(Err(partial()));

        assert_eq!(kind(&sent), Kind::Sent);
        assert_eq!(sent.action(), None, "a retry would send the accepted transaction again");
        assert_eq!(sent.button().state, GemButtonState::Disabled);
        assert!(sent.send_started(), "the fee and payment asset stay as they were sent");
        assert_eq!(kind(&sent.refreshed()), Kind::Sent);
        assert_eq!(kind(&sent.reloaded()), Kind::Sent, "a reload cannot bring Confirm back");
        assert_eq!(kind(&sent.tapped()), Kind::Sent);
    }
}
