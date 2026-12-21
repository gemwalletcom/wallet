// Copyright (c). Gem Wallet. All rights reserved.

import BigInt
import Components
import Foundation
import struct Gemstone.AssetPrice
import func Gemstone.confirmErrorInfo
import struct Gemstone.GemBalanceRequirement
import enum Gemstone.GemConfirmError
import struct Gemstone.GemConfirmErrorInfo
import enum Gemstone.GemConfirmRowContent
import struct Gemstone.GemConfirmSnapshot
import enum Gemstone.GemListRow
import struct Gemstone.PaymentVerification
import GemstonePrimitives
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import InfoSheet
import Localization
import Observation
import Primitives
import PrimitivesComponents
import PrimitivesTestKit
import Store
import Testing
@testable import Transfer
@testable import TransferTestKit

@MainActor
struct ConfirmTransferSceneViewModelTests {
    @Test(.timeLimit(.minutes(1)))
    func selectingAPaymentAssetReloadsWithIt() async {
        let eth = Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18)
        let bnb = Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18)
        let selecting = GemConfirmSnapshot.mock(revision: 1, phase: .loading, transfer: .mock(inputType: .transfer(asset: eth.toGem())))
        let confirmation = GemConfirmationMock(
            current: .mock(
                phase: .ready,
                transfer: .mock(inputType: .transfer(asset: eth.toGem())),
                viewState: .mock(sections: [.details(rows: [.paymentAsset(title: .payWith, symbol: "ETH", link: .enabled, assetIds: [eth.id, bnb.id])])]),
            ),
            script: [selecting, selecting, .mock(revision: 1, phase: .ready, transfer: .mock(inputType: .transfer(asset: bnb.toGem())))],
        )
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.onSelectPaymentAsset([eth.id, bnb.id])
        guard case let .paymentAsset(selection)? = model.isPresentingSheet else {
            Issue.record("Expected the asset picker")
            return
        }
        #expect(selection == .payment(assetIds: [eth.id, bnb.id]))

        model.selectPaymentAsset(bnb)
        #expect(model.isPresentingSheet == nil)
        #expect(model.snapshot == selecting)

        await model.waitUntil { $0.snapshot.phase == .ready }

        #expect(confirmation.calls == [.selectPaymentAsset(bnb.id), .preload(1), .load(1)])
        #expect(model.transfer.chain == .smartChain)
    }

    @Test
    func verificationOpensTheForm() {
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(
            viewState: .mock(verification: PaymentVerification(url: "https://walletconnect.com/collect")),
        )))

        model.onSelectVerification()

        guard case let .paymentVerification(url)? = model.isPresentingSheet else {
            Issue.record("Expected the verification sheet")
            return
        }
        #expect(url.absoluteString == "https://walletconnect.com/collect")
    }

    @Test(.timeLimit(.minutes(1)))
    func paymentVerifiedClosesTheFormAndReloads() async {
        let loaded = GemConfirmSnapshot.mock(revision: 2, phase: .ready, action: .execute)
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, phase: .failed), script: [.mock(revision: 2), .mock(revision: 2), loaded])
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)
        model.isPresentingSheet = .paymentVerification(URL(string: "https://walletconnect.com/collect")!)

        model.onPaymentVerified()
        #expect(model.isPresentingSheet == nil)

        await model.waitUntil { $0.snapshot == loaded }
        #expect(confirmation.calls == [.reload, .preload(2), .load(2)])
    }

    @Test
    func recipientItemModel() {
        let address = "bc1qml9s2f9k8wc0882x63lyplzp97srzg2c39fyaw"
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(
            viewState: .mock(sections: [.details(rows: [.recipient(row: .mock(address: address))])]),
        )))

        guard let item = model.sections.first?.values.first, case let .recipient(row) = model.itemModel(for: item) else {
            Issue.record("Expected recipient item model")
            return
        }
        #expect(row.address == address)
    }

    @Test(.timeLimit(.minutes(1)))
    func feeChangeReadsTheNewSnapshotAndLoadsIt() async {
        var changed = GemConfirmSnapshot.mock(revision: 2, phase: .loading)
        changed.networkFee = .mock(fee: .mock())
        let loaded = GemConfirmSnapshot.mock(revision: 2, phase: .ready, action: .execute)
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, phase: .ready, action: .execute), script: [changed, changed, loaded])
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.changeFeeSelection(.priority(priority: .fast))

        #expect(model.snapshot == changed)
        #expect(model.feeModel.feeListItem.subtitle != nil)

        await model.waitUntil { $0.snapshot == loaded }
        #expect(confirmation.calls == [.selectFee(.priority(priority: .fast)), .preload(2), .load(2)])
    }

    @Test
    func refreshAwaitsTheLoadOfTheRevisionItCreated() async {
        let loaded = GemConfirmSnapshot.mock(revision: 2, phase: .ready, action: .execute)
        let confirmation = GemConfirmationMock(
            current: .mock(revision: 1, phase: .ready, action: .execute),
            script: [.mock(revision: 2), .mock(revision: 2), loaded],
        )
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        await model.refresh(.user)

        #expect(confirmation.calls == [.reload, .preload(2), .load(2)])
        #expect(model.snapshot == loaded)
    }

    @Test
    func refreshWithoutANewRevisionLoadsNothing() async {
        let confirmation = GemConfirmationMock(current: .mock(revision: 1))
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        await model.refresh(.timer)

        #expect(confirmation.calls == [.refresh])
    }

    @Test
    func loadPreloadsThenLoadsAndShowsTheAnswer() async {
        var loaded = GemConfirmSnapshot.mock(revision: 4, phase: .ready, action: .execute)
        loaded.networkFee = .mock(fee: .mock())
        let confirmation = GemConfirmationMock(current: .mock(revision: 4), script: [.mock(revision: 4), loaded])
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)
        #expect(model.feeModel.feeListItem.subtitle == nil)

        await model.load()

        #expect(confirmation.calls == [.preload(4), .load(4)])
        #expect(model.snapshot == confirmation.current)
        #expect(model.snapshot.revision == 4)
        #expect(model.feeModel.feeListItem.subtitle != nil)
    }

    @Test(.timeLimit(.minutes(1)))
    func retryButtonReloads() async {
        let loaded = GemConfirmSnapshot.mock(revision: 2, phase: .ready, action: .execute)
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, phase: .failed, action: .load), script: [.mock(revision: 2), .mock(revision: 2), loaded])
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.onSelectConfirm()

        await model.waitUntil { $0.snapshot == loaded }
        #expect(confirmation.calls == [.reload, .preload(2), .load(2)])
    }

    @Test
    func confirmSendsTheShownRevision() async {
        let confirmation = GemConfirmationMock(
            current: .mock(revision: 3, phase: .ready, action: .execute),
            script: [.mock(revision: 3, phase: .sending), .mock(revision: 3, phase: .sent)],
            outcome: .done(result: .sent(hashes: ["hash"], message: nil)),
        )
        let result = await withCheckedContinuation { completed in
            let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation, onComplete: { completed.resume(returning: $0) })
            model.onSelectConfirm()
            #expect(model.isConfirming)
        }

        #expect(result == .sent(hashes: ["hash"], message: nil))
        #expect(confirmation.calls == [.startSend(3), .submit])
    }

    @Test
    func aTapCoreRefusesDoesNotSubmit() {
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, phase: .ready, action: .execute), sendStarts: false)
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.onSelectConfirm()

        #expect(confirmation.calls == [.startSend(1)])
        #expect(!model.isConfirming)
    }

    @Test
    func aTapAfterAFeeChangeDoesNotSubmit() {
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, phase: .ready, action: .execute), script: [.mock(revision: 2, phase: .loading)])
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.changeFeeSelection(.priority(priority: .fast))
        model.onSelectConfirm()

        #expect(confirmation.calls == [.selectFee(.priority(priority: .fast))])
        #expect(!model.isConfirming)
    }

    @Test(.timeLimit(.minutes(1)))
    func submitErrorShowsTheAlert() async {
        let confirmation = GemConfirmationMock(
            current: .mock(phase: .ready, action: .execute),
            script: [.mock(phase: .sending), .mock(phase: .ready, action: .execute)],
            outcome: .failed(error: .Load(msg: "panic")),
        )
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.onSelectConfirm()
        while model.isPresentingAlertMessage == nil {
            await withCheckedContinuation { changed in
                withObservationTracking { _ = model.isPresentingAlertMessage } onChange: { changed.resume() }
            }
        }

        #expect(model.snapshot == confirmation.current)
        #expect(!model.isConfirming)
    }

    @Test(.timeLimit(.minutes(1)))
    func cancelledSubmitShowsNoAlert() async {
        let confirmation = GemConfirmationMock(
            current: .mock(phase: .ready, action: .execute),
            script: [.mock(phase: .sending), .mock(phase: .ready, action: .execute)],
            outcome: .cancelled,
        )
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.onSelectConfirm()
        while model.isConfirming {
            await withCheckedContinuation { changed in
                withObservationTracking { _ = model.snapshot } onChange: { changed.resume() }
            }
        }

        #expect(model.isPresentingAlertMessage == nil)
        #expect(model.snapshot == confirmation.current)
    }

    @Test
    func sectionsMapTheViewState() {
        let network = GemConfirmRowContent.row(row: .network(title: .network, chain: Chain.ethereum.rawValue, name: "Ethereum"))
        let modify = GemConfirmRowContent.details(details: .perpetualModify(row: .network(title: .network, chain: Chain.hyperCore.rawValue, name: "Hyperliquid")))
        let warnings: [GemListRow] = [.notice(title: .unlimitedApproval, message: .unlimitedApprovalWarning, kind: .warning, info: nil)]
        let primary: [GemListRow] = [.field(title: .rowTitle(title: .contract), value: .text(text: "0x1"))]
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(viewState: .mock(sections: [
            .header,
            .details(rows: [network, modify]),
            .warnings(rows: warnings),
            .payload(primary: primary, secondary: []),
            .networkFee,
        ]))))
        let sections = model.sections

        #expect(sections.map(\.id) == ["header", "details", "warnings", "payload", "fee"])
        #expect(sections[0].values == [.header])
        #expect(sections[1].values == [.row(0, network), .row(1, modify)])
        #expect(sections[2].values == [.warnings(warnings)])
        #expect(sections[3].values == [.payload(primary: primary, secondary: [])])
        #expect(sections[4].values == [.networkFee])
    }

    @Test
    func scanTransactionMaliciousError() throws {
        let model = ConfirmTransferSceneViewModel.mock()
        try model.onSelectListError(errorInfo(.ScanMalicious))

        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected maliciousTransaction sheet")
            return
        }
        #expect(sheet.title == .maliciousTransaction)
    }

    @Test
    func loadPresentsTheSheetOnceAndASecondLoadLeavesItClosed() async {
        let confirmation = GemConfirmationMock()
        confirmation.script = [.mock(), .mock(phase: .failed, viewState: .mock(sheet: confirmation.errorInfo(error: .ScanMalicious))), .mock(phase: .failed)]
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        await model.load()
        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected maliciousTransaction sheet")
            return
        }
        #expect(sheet.title == .maliciousTransaction)

        model.isPresentingSheet = nil
        await model.load()

        #expect(model.isPresentingSheet == nil)
        #expect(confirmation.calls == [.preload(0), .load(0), .sheetShown(0), .preload(0), .load(0)])
    }

    @Test
    func aSheetFromALoadReplacesTheOpenSheetOnce() async {
        let confirmation = GemConfirmationMock()
        confirmation.script = [.mock(), .mock(phase: .failed, viewState: .mock(sheet: confirmation.errorInfo(error: .ScanMalicious))), .mock(phase: .failed)]
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)
        model.isPresentingSheet = .networkFeeSelector

        await model.load()

        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected maliciousTransaction sheet")
            return
        }
        #expect(sheet.title == .maliciousTransaction)
        #expect(confirmation.calls == [.preload(0), .load(0), .sheetShown(0)])
    }

    @Test
    func scanTransactionMemoRequiredError() throws {
        let model = ConfirmTransferSceneViewModel.mock()
        try model.onSelectListError(errorInfo(.ScanMemoRequired(symbol: "BTC")))

        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected memoRequired sheet")
            return
        }
        #expect(sheet.description == .memoRequired(symbol: "BTC"))
    }

    @Test
    func insufficientNetworkFeeErrorShowsRequiredAmount() throws {
        let model = ConfirmTransferSceneViewModel.mock()
        let required = BigInt(21_000_000_000_000)
        try model.onSelectListError(errorInfo(.InsufficientNetworkFee(
            asset: Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(),
            requirement: GemBalanceRequirement(required: required, available: 0, shortfall: required),
        )))

        guard case let .info(sheet) = model.isPresentingSheet, case let .insufficientNetworkFeeBalance(required, _, _, shortfall) = sheet.description else {
            Issue.record("Expected insufficientNetworkFee sheet")
            return
        }
        #expect(required?.amount.value == 0.000021)
        #expect(shortfall?.value == 0.000021)
    }

    @Test
    func insufficientNetworkFeeBuyActionUsesSmallDefaultAmount() throws {
        let eth = Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18)
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: eth.toGem())))
        try model.onSelectListError(errorInfo(.InsufficientNetworkFee(asset: eth.toGem(), requirement: nil)))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action else {
            Issue.record("Expected insufficientNetworkFee sheet")
            return
        }

        model.onInfoAction(action)

        guard case let .fiatConnect(_, _, amount) = model.isPresentingSheet else {
            Issue.record("Expected fiatConnect sheet")
            return
        }
        #expect(amount == 10, "a fee sheet buys the small fee amount Core names, not the default buy amount")
    }

    @Test
    func tronInsufficientBalanceActionShowsGetOptions() throws {
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: Primitives.Asset.mock(
            id: .mock(chain: .tron, tokenId: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
            name: "Tether USD",
            symbol: "USDT",
            decimals: 6,
            type: .trc20,
        ).toGem())))
        try model.onSelectListError(errorInfo(.InsufficientBalance(
            asset: Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).toGem(),
            requirement: GemBalanceRequirement(required: 36_798_300, available: 36_070_000, shortfall: 728_300),
        )))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action else {
            Issue.record("Expected balanceRequired sheet")
            return
        }
        #expect(sheet.title == .balanceRequired(symbol: "TRX"))
        #expect(sheet.description.text == Localized.Info.balanceRequiredDescription(
            "36.7983 TRX".boldMarkdown(),
            "36.07 TRX".boldMarkdown(),
            "0.7283 TRX".boldMarkdown(),
        ))

        model.onInfoAction(action)

        guard case let .getAsset(asset, acquire) = model.isPresentingSheet else {
            Issue.record("Expected getAsset sheet")
            return
        }
        #expect(asset.asset.id == Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).id)
        #expect(acquire.buyAmount == nil)
    }

    @Test
    func tronTokenInsufficientBalancePreservesAsset() throws {
        let asset = Asset.mock(id: .mock(chain: .tron, tokenId: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"), name: "Tether USD", symbol: "USDT", decimals: 6, type: .trc20)
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: asset.toGem())))
        try model.onSelectListError(errorInfo(.InsufficientBalance(asset: asset.toGem(), requirement: GemBalanceRequirement(required: 2, available: 1, shortfall: 1))))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action else {
            Issue.record("Expected balanceRequired sheet")
            return
        }
        model.onInfoAction(action)

        guard case let .getAsset(sheetAsset, acquire) = model.isPresentingSheet else {
            Issue.record("Expected getAsset sheet")
            return
        }
        #expect(sheetAsset.asset.id == asset.id)
        #expect(sheetAsset.address == model.assetAcquisitionWallet.accounts.first { $0.chain == .tron }?.address)
        #expect(acquire.buyAmount == nil)
    }

    @Test
    func insufficientBalanceBuyActionUsesErrorAsset() throws {
        let asset = Asset.mock(id: .mock(chain: .ethereum, tokenId: "0xdAC17F958D2ee523a2206206994597C13D831ec7"), name: "Tether", symbol: "USDT", decimals: 6, type: .erc20)
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: asset.toGem())))
        try model.onSelectListError(errorInfo(.InsufficientBalance(asset: asset.toGem(), requirement: GemBalanceRequirement(required: 2, available: 1, shortfall: 1))))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action else {
            Issue.record("Expected balanceRequired sheet")
            return
        }
        model.onInfoAction(action)

        guard case let .fiatConnect(assetAddress, _, amount) = model.isPresentingSheet else {
            Issue.record("Expected fiatConnect sheet")
            return
        }
        #expect(assetAddress.asset.id == asset.id)
        #expect(amount == nil)
    }

    @Test
    func insufficientNetworkFeeSheetShowsRequiredFeeWithFiat() {
        let asset = Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18)
        let feeAsset = asset.chain.asset
        let error = GemConfirmError.InsufficientNetworkFee(
            asset: asset.toGem(),
            requirement: GemBalanceRequirement(required: 2_000_000_000_000_000, available: 0, shortfall: 2_000_000_000_000_000),
        )
        let sheet = { (prices: [AssetPrice]) in
            confirmErrorInfo(error: error, prices: prices, currency: Currency.usd.toGem(), inputAssetId: asset.id, feeAssetId: feeAsset.id).map(\.infoSheet.description.text)
        }

        #expect(sheet([AssetPrice(assetId: asset.id, price: 2000, priceChangePercentage24h: 0, updatedAt: .now)]) == Localized.Info.InsufficientNetworkFeeBalance.description(
            "0.002 ETH (~$4.00)".boldMarkdown(),
            feeAsset.name.boldMarkdown(),
            "0 ETH".boldMarkdown(),
            "0.002 ETH".boldMarkdown(),
        ))
        #expect(sheet([]) == Localized.Info.InsufficientNetworkFeeBalance.description(
            "0.002 ETH".boldMarkdown(),
            feeAsset.name.boldMarkdown(),
            "0 ETH".boldMarkdown(),
            "0.002 ETH".boldMarkdown(),
        ))
    }

    @Test
    func tronInsufficientNetworkFeeUsesFeeAsset() throws {
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: Primitives.Asset.mock(
            id: .mock(chain: .tron, tokenId: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
            name: "Tether USD",
            symbol: "USDT",
            decimals: 6,
            type: .trc20,
        ).toGem())))
        try model.onSelectListError(errorInfo(.InsufficientNetworkFee(asset: Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).toGem(), requirement: nil)))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action, case let .acquire(sheetAsset, _) = action else {
            Issue.record("Expected insufficientNetworkFee sheet")
            return
        }
        #expect(sheetAsset.id == Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).id)
        #expect(action.title == Localized.Asset.getAsset("TRX"))

        model.onInfoAction(action)

        guard case let .getAsset(asset, acquire) = model.isPresentingSheet else {
            Issue.record("Expected getAsset sheet")
            return
        }
        #expect(asset.asset.id == Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).id)
        #expect(acquire.buyAmount != nil)
    }

    private func errorInfo(_ error: GemConfirmError) throws -> GemConfirmErrorInfo {
        try #require(GemConfirmationMock().errorInfo(error: error))
    }
}

private extension ConfirmTransferSceneViewModel {
    func waitUntil(_ condition: (ConfirmTransferSceneViewModel) -> Bool) async {
        while !condition(self) {
            await withCheckedContinuation { changed in
                withObservationTracking { _ = snapshot } onChange: { changed.resume() }
            }
        }
    }
}
