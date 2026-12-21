// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import struct Gemstone.GemAcquireAsset
import protocol Gemstone.GemConfirmationProtocol
import struct Gemstone.GemConfirmButton
import enum Gemstone.GemConfirmDetails
import enum Gemstone.GemConfirmError
import struct Gemstone.GemConfirmErrorInfo
import enum Gemstone.GemConfirmFeeSelection
import enum Gemstone.GemConfirmRowContent
import enum Gemstone.GemConfirmSection
import struct Gemstone.GemConfirmSnapshot
import struct Gemstone.GemConfirmViewState
import struct Gemstone.GemFeeRateRows
import enum Gemstone.GemInfoAction
import enum Gemstone.GemInfoTopic
import enum Gemstone.GemListRow
import protocol Gemstone.GemPreferencesServiceProtocol
import enum Gemstone.GemRefreshKind
import enum Gemstone.GemSubmitOutcome
import enum Gemstone.GemSubmitResult
import struct Gemstone.GemTransferData
import struct Gemstone.SimulationResult
import GemstonePrimitives
import GemstoneServices
import InfoSheet
import Localization
import Primitives
import PrimitivesComponents
import Store
import Style
import SwiftUI
import WalletConnector

@Observable
@MainActor
public final class ConfirmTransferSceneViewModel {
    private(set) var snapshot: GemConfirmSnapshot

    public var isPresentingSheet: ConfirmTransferSheetType?

    public var isPresentingAlertMessage: AlertMessage?

    private let request: ConfirmTransferRequest
    private let wallet: Wallet
    private let onComplete: ((GemSubmitResult) -> Void)?

    private let confirmation: any GemConfirmationProtocol

    public init(
        request: ConfirmTransferRequest,
        wallet: Wallet,
        confirmation: any GemConfirmationProtocol,
        onComplete: ((GemSubmitResult) -> Void)?,
    ) {
        self.request = request
        self.wallet = wallet
        self.confirmation = confirmation
        self.onComplete = onComplete

        snapshot = confirmation.snapshot()
    }

    var viewState: GemConfirmViewState {
        snapshot.viewState
    }

    var payloadDetailsListItem: ListItemModel {
        ListItemModel(title: Localized.Common.details)
    }

    var title: String {
        viewState.title.title
    }

    var progressMessage: String {
        Localized.Common.loading
    }

    var isConfirming: Bool {
        switch snapshot.phase {
        case .sending: true
        case .loading, .ready, .failed, .sent: false
        }
    }

    var transfer: GemTransferData { snapshot.transfer }

    public var details: GemConfirmDetails? {
        viewState.sections.lazy.compactMap(\.details).first
    }

    public var payload: (primary: [GemListRow], secondary: [GemListRow])? {
        viewState.sections.lazy.compactMap(\.payload).first
    }

    var refreshKind: GemRefreshKind { .confirm(chain: transfer.chain.rawValue) }

    var confirmButtonModel: ConfirmButtonViewModel {
        ConfirmButtonViewModel(
            button: viewState.button,
            onAction: { [weak self] in self?.onSelectConfirm() },
        )
    }

    public var feeModel: NetworkFeeSceneViewModel {
        NetworkFeeSceneViewModel(
            screen: snapshot.networkFee,
            onSelect: { [weak self] in self?.changeFeeSelection($0) },
            onSelectFeeAsset: { [weak self] in self?.selectFeeAsset($0) },
        )
    }
}

// MARK: - Sections

extension ConfirmTransferSceneViewModel {
    public var sections: [ListSection<ConfirmTransferItem>] {
        viewState.sections.map { section in
            switch section {
            case .header: ListSection(type: .header, [.header])
            case let .notice(row): ListSection(type: .notice, [.notice(row)])
            case let .details(rows): ListSection(type: .details, rows.enumerated().map { .row($0.offset, $0.element) })
            case let .message(text): ListSection(type: .message, title: Localized.SignMessage.message, [.message(text)])
            case let .warnings(rows): ListSection(type: .warnings, [.warnings(rows)])
            case let .payload(primary, secondary): ListSection(type: .payload, [.payload(primary: primary, secondary: secondary)])
            case let .balanceChanges(rows): ListSection(type: .balanceChanges, rows.enumerated().map { .balanceChange($0.offset, $0.element) })
            case .networkFee: ListSection(type: .fee, [.networkFee])
            case .verification: ListSection(type: .fee, [.verification])
            case let .error(error, info): ListSection(type: .error, [.error(error, info)])
            }
        }
    }

    public func itemModel(for item: ConfirmTransferItem) -> ConfirmTransferItemModel {
        switch item {
        case .header:
            .header(snapshot.header)
        case let .notice(row):
            .row(row)
        case let .warnings(rows):
            .warnings(rows)
        case let .row(_, content):
            content.itemModel
        case .verification:
            verificationItem
        case let .message(text):
            .message(text)
        case let .payload(primary, secondary):
            .payload(primary: primary, secondary: secondary)
        case let .balanceChange(_, row):
            .row(row)
        case .networkFee:
            ConfirmNetworkFeeViewModel(
                feeRow: viewState.feeRow,
                onInfo: { [weak self] in self?.onInfo($0) },
            ).itemModel
        case let .error(error, info):
            errorItem(error, info: info)
        }
    }

    private var verificationItem: ConfirmTransferItemModel {
        .verification(
            ListItemModel(
                title: Localized.Info.paymentVerificationTitle,
                subtitle: "",
                subtitleStyle: TextStyle(font: .body, color: Colors.orange),
                subtitleTagType: .image(Image(systemName: SystemImage.clockBadgeExclamationmark)),
                infoAction: onSelectVerificationInfo,
            ),
        )
    }

    private func errorItem(_ error: GemConfirmError, info: GemConfirmErrorInfo?) -> ConfirmTransferItemModel {
        .error(
            title: Localized.Errors.errorOccurred,
            error: error,
            onInfoAction: info.map { info in { [weak self] in self?.onSelectListError(info) } },
        )
    }
}

// MARK: - Business Logic

extension ConfirmTransferSceneViewModel {
    func onSelectListError(_ info: GemConfirmErrorInfo) {
        isPresentingSheet = .info(info.infoSheet)
    }

    func onInfo(_ topic: GemInfoTopic) {
        isPresentingSheet = .info(topic.infoSheet)
    }

    public func onInfoAction(_ action: GemInfoAction) {
        switch action {
        case let .acquire(asset, acquire): onSelectGetAsset(asset.toPrimitives(), acquire: acquire)
        case .learnMore, .buy, .continue: break
        }
    }

    public func onSelectPayloadAddress(_ address: String) {
        onSelectAddress(ChainAddress(chain: transfer.chain, address: address))
    }

    func onSelectPayloadDetails() {
        isPresentingSheet = .payloadDetails
    }

    func onSelectPaymentAsset(_ assetIds: [AssetId]) {
        isPresentingSheet = .paymentAsset(.payment(assetIds: assetIds))
    }

    public func selectPaymentAsset(_ asset: Asset) {
        isPresentingSheet = nil
        confirmation.selectPaymentAsset(assetId: asset.id)
        sync()
        Task { await load() }
    }

    func onSelectVerification() {
        guard let verification = viewState.verification, let url = URL(string: verification.url) else { return }
        isPresentingSheet = .paymentVerification(url)
    }

    func onSelectVerificationInfo() {
        isPresentingSheet = .info(GemInfoTopic.paymentVerification.infoSheet)
    }

    public func onPaymentVerified() {
        isPresentingSheet = nil
        confirmation.reload()
        sync()
        Task { await load() }
    }

    public func onPaymentVerificationFailed() {
        isPresentingSheet = nil
        isPresentingAlertMessage = AlertMessage(message: Localized.Errors.errorOccurred)
    }

    func onSelectFeePicker() {
        isPresentingSheet = .networkFeeSelector
    }

    func onSelectSwapDetails() {
        isPresentingSheet = .swapDetails
    }

    func onSelectPerpetualDetails(_ model: PerpetualDetailsViewModel) {
        isPresentingSheet = .perpetualDetails(model)
    }

    func onSelectAddress(_ chainAddress: ChainAddress) {
        isPresentingSheet = .addressDetails(chainAddress)
    }

    func onSelectConfirm() {
        switch snapshot.action {
        case .load:
            confirmation.reload()
            sync()
            Task { await load() }
        case .execute: confirm()
        case .none: break
        }
    }

    func load() async {
        let revision = snapshot.revision
        await confirmation.preload(revision: revision)
        sync()
        guard !Task.isCancelled else { return }
        await confirmation.load(revision: revision)
        sync()
    }

    func refresh(_ source: RefreshSource) async {
        let revision = snapshot.revision
        switch source {
        case .timer: confirmation.refresh()
        case .user: confirmation.reload()
        }
        sync()
        guard snapshot.revision != revision else { return }
        await load()
    }

    func changeFeeSelection(_ selection: GemConfirmFeeSelection) {
        confirmation.selectFee(selection: selection)
        sync()
        Task { await load() }
    }

    private func selectFeeAsset(_ assetId: AssetId) {
        confirmation.selectFeeAsset(assetId: assetId)
        sync()
        Task { await load() }
    }

    private func sync() {
        snapshot = confirmation.snapshot()
        guard let sheet = viewState.sheet else { return }
        isPresentingSheet = .info(sheet.infoSheet)
        confirmation.sheetShown(revision: snapshot.revision)
        snapshot = confirmation.snapshot()
    }
}

// MARK: - Private

extension ConfirmTransferSceneViewModel {
    private func onSelectGetAsset(_ asset: Asset, acquire: GemAcquireAsset) {
        guard let account = try? wallet.account(for: asset.chain) else { return }
        let assetAddress = AssetAddress(asset: asset, address: account.address)
        switch acquire.flow {
        case .options:
            isPresentingSheet = .getAsset(assetAddress, acquire: acquire)
        case .fiat:
            isPresentingSheet = .fiatConnect(
                assetAddress: assetAddress,
                wallet: wallet,
                amount: acquire.buyAmount.map(Int.init),
            )
        }
    }

    private func confirm() {
        let started = confirmation.startSend(revision: snapshot.revision)
        sync()
        guard started else { return }
        Task { await submit() }
    }

    func submit() async {
        let outcome = await withBackgroundTask { await confirmation.submit() }
        sync()
        switch outcome {
        case let .done(result):
            if let transactionId = result.transactionId() {
                request.delegate?(.success(transactionId))
            }
            UINotificationFeedbackGenerator().notificationOccurred(.success)
            onComplete?(result)
        case let .partial(error), let .failed(error):
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            isPresentingAlertMessage = AlertMessage(title: Localized.Errors.transferError, message: error.display().localizedDescription)
            debugLog("confirm transaction error: \(error)")
        case .cancelled, .skipped:
            break
        }
    }

    public var assetAcquisitionWallet: Wallet {
        wallet
    }
}
