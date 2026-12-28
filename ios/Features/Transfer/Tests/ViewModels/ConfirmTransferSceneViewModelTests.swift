// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import struct Gemstone.AssetPrice
import func Gemstone.confirmErrorInfo
import struct Gemstone.GemBalanceRequirement
import enum Gemstone.GemConfirmError
import enum Gemstone.GemConfirmRowContent
import struct Gemstone.GemConfirmSnapshot
import enum Gemstone.GemListRow
import struct Gemstone.GemNetworkFeeChange
import enum Gemstone.GemSubmitOutcome
import struct Gemstone.GemSubmitResult
import struct Gemstone.PaymentVerification
import GemstonePrimitives
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import InfoSheet
import Localization
import Primitives
import PrimitivesComponents
import PrimitivesTestKit
import Store
import Testing
@testable import Transfer
@testable import TransferTestKit

@MainActor
struct ConfirmTransferSceneViewModelTests {
    @Test
    func loadPreloadsThenLoadsAndShowsTheAnswer() async {
        let loaded = GemConfirmSnapshot.mock(revision: 4, action: .execute)
        let confirmation = GemConfirmationMock(current: .mock(revision: 4), script: [.mock(revision: 4), loaded])
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        await model.load()

        #expect(confirmation.calls == [.preload(4), .load(4)])
        #expect(model.snapshot == loaded)
    }

    @Test
    func everyCommandShowsItsNewRevision() async {
        let asset = Asset.mock(id: .mock(chain: .smartChain))
        let fastFee = GemNetworkFeeChange(selection: .priority(priority: .fast))
        let commands: [(GemConfirmationMock.Call, (ConfirmTransferSceneViewModel) async -> Void)] = [
            (.changeFee(fastFee), { $0.changeFee(fastFee) }),
            (.selectPaymentAsset(asset.id), { $0.selectPaymentAsset(asset) }),
            (.refresh, { $0.refresh(.timer) }),
            (.reload, { $0.refresh(.user) }),
            (.reload, { await $0.onSelectConfirm(revision: 0) }),
            (.reload, { $0.onPaymentVerified() }),
        ]

        for (call, command) in commands {
            let confirmation = GemConfirmationMock(current: .mock(revision: 1, action: .load), script: [.mock(revision: 2)])
            let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

            await command(model)

            #expect(confirmation.calls == [call])
            #expect(model.snapshot == .mock(revision: 2))
        }
    }

    @Test
    func pickingAPaymentAssetClosesThePicker() {
        let asset = Asset.mock(id: .mock(chain: .smartChain))
        let model = ConfirmTransferSceneViewModel.mock()

        model.onSelectPaymentAsset([asset.id])
        guard case let .paymentAsset(selection)? = model.isPresentingSheet else {
            Issue.record("Expected the asset picker")
            return
        }
        #expect(selection == .payment(assetIds: [asset.id]))

        model.selectPaymentAsset(asset)
        #expect(model.isPresentingSheet == nil)
    }

    @Test
    func aVerifiedPaymentClosesItsForm() {
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(
            viewState: .mock(verification: PaymentVerification(url: "https://walletconnect.com/collect")),
        )))

        model.onSelectVerification()
        guard case let .paymentVerification(url)? = model.isPresentingSheet else {
            Issue.record("Expected the verification sheet")
            return
        }
        #expect(url.absoluteString == "https://walletconnect.com/collect")

        model.onPaymentVerified()
        #expect(model.isPresentingSheet == nil)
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

    @Test
    func aRowKeepsItsPlaceWhenItsContentChanges() async {
        let preloaded = GemConfirmSnapshot.mock(viewState: .mock(sections: [.details(rows: [.recipient(row: .mock(address: "0x1"))])]))
        let loaded = GemConfirmSnapshot.mock(viewState: .mock(sections: [.details(rows: [.recipient(row: .mock(address: "0x2"))])]))
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: preloaded, script: [preloaded, loaded]))
        let row = model.sections.first?.values.first

        await model.load()

        #expect(model.sections.first?.values.first != row)
        #expect(model.sections.first?.values.first?.id == row?.id)
    }

    @Test
    func sectionsMapTheViewState() {
        let network = GemConfirmRowContent.row(row: .network(title: .network, chain: Chain.ethereum.rawValue, name: "Ethereum"))
        let modify = GemConfirmRowContent.row(row: .network(title: .network, chain: Chain.hyperCore.rawValue, name: "Hyperliquid"))
        let warnings: [GemListRow] = [.notice(title: .unlimitedApproval, message: .unlimitedApprovalWarning, kind: .warning, info: nil)]
        let change = GemListRow.assetChange(
            name: "Tether",
            icon: .mock(),
            amount: .mock(value: 1, unit: .currency(code: "USD"), display: .number(precision: .fraction(min: 2, max: 2)), notation: .signed, tone: .plain, rounding: .toNearest),
        )
        let primary: [GemListRow] = [.field(title: .rowTitle(title: .contract), value: .text(text: "0x1"))]
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(current: .mock(viewState: .mock(sections: [
            .header,
            .details(rows: [network, modify]),
            .warnings(rows: warnings),
            .payload(primary: primary, secondary: []),
            .balanceChanges(rows: [change]),
            .networkFee,
        ]))))
        let sections = model.sections

        #expect(sections.map(\.id) == ["header", "details", "warnings", "payload", "balanceChanges", "fee"])
        #expect(sections[0].values == [.header])
        #expect(sections[1].values == [.row(0, network), .row(1, modify)])
        #expect(sections[2].values == [.warnings(warnings)])
        #expect(sections[3].values == [.payload(primary: primary, secondary: [])])
        #expect(sections[4].values == [.balanceChange(0, change)])
        #expect(sections[5].values == [.networkFee])
    }

    @Test
    func confirmSendsTheShownRevision() async {
        let result = GemSubmitResult(transactionId: "hash", message: nil)
        let confirmation = GemConfirmationMock(current: .mock(revision: 3, action: .execute), outcome: .done(result: result))
        var completed: [GemSubmitResult] = []
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation, onComplete: { completed.append($0) })

        await model.onSelectConfirm(revision: 3)

        #expect(confirmation.calls == [.prepareSubmit(3), .submit])
        #expect(completed == [result])
        #expect(model.isCompleted)
    }

    @Test
    func aTapSendsTheRevisionItsButtonWasDrawnWith() async {
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, action: .execute), script: [.mock(revision: 2, action: .execute)], isSubmitPrepared: false)
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)
        let drawn = model.snapshot.revision

        model.refresh(.timer)
        await model.onSelectConfirm(revision: drawn)

        #expect(model.snapshot.revision == 2)
        #expect(confirmation.calls == [.refresh, .prepareSubmit(1)])
    }

    @Test
    func aTapCoreRefusesDoesNotSubmit() async {
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, action: .execute), script: [.mock(revision: 2)], isSubmitPrepared: false)
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        await model.onSelectConfirm(revision: 1)

        #expect(confirmation.calls == [.prepareSubmit(1)])
        #expect(model.snapshot == .mock(revision: 2), "the tap shows what Core answered")
    }

    @Test
    func aTapAfterAFeeChangeDoesNotSubmit() async {
        let fastFee = GemNetworkFeeChange(selection: .priority(priority: .fast))
        let confirmation = GemConfirmationMock(current: .mock(revision: 1, action: .execute), script: [.mock(revision: 2)])
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.changeFee(fastFee)
        await model.onSelectConfirm(revision: 1)

        #expect(confirmation.calls == [.changeFee(fastFee)])
    }

    @Test
    func aFinishedSubmitAlertsOnlyWhenItFailed() async {
        let outcomes: [(GemSubmitOutcome, GemConfirmSnapshot, Bool)] = [
            (.failed(error: .Load(msg: "panic")), .mock(action: .execute), true),
            (.partialBroadcast(error: .PartialBroadcast(hashes: ["hash-1"], msg: "second leg failed")), .mock(), true),
            (.cancelled, .mock(action: .execute), false),
        ]

        for (outcome, snapshot, showsAlert) in outcomes {
            let model = ConfirmTransferSceneViewModel.mock(
                confirmation: GemConfirmationMock(current: .mock(isSending: true), script: [snapshot], outcome: outcome),
                onComplete: { _ in Issue.record("only a sent transaction completes the screen") },
            )

            await model.submit()

            #expect((model.isPresentingAlertMessage != nil) == showsAlert)
            #expect(!model.isCompleted)
            #expect(model.snapshot == snapshot)
        }
    }

    @Test
    func anErrorRowOpensItsSheetOnlyWhenCoreNamesOne() throws {
        let error = GemConfirmError.ScanMalicious
        let info = try #require(GemConfirmationMock().errorInfo(error: error))
        let model = ConfirmTransferSceneViewModel.mock()

        guard case let .error(title, value, action) = model.itemModel(for: .error(error, info)),
              case let .error(_, _, noAction) = model.itemModel(for: .error(.Offline, nil))
        else {
            Issue.record("Expected error rows")
            return
        }
        #expect(title == Localized.Errors.errorOccurred)
        #expect(value as? GemConfirmError == error)
        #expect(noAction == nil)

        action?()
        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected maliciousTransaction sheet")
            return
        }
        #expect(sheet.title == .maliciousTransaction)
    }

    @Test
    func aSheetFromALoadReplacesTheOpenSheetOnce() async {
        let confirmation = GemConfirmationMock()
        confirmation.script = [.mock(), .mock(viewState: .mock(sheet: confirmation.errorInfo(error: .ScanMalicious)))]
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
    func anErrorSheetLeadsToTheAssetItOffers() throws {
        let eth = Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18)
        let usdt = Asset.mock(id: .mock(chain: .ethereum, tokenId: "0xdAC17F958D2ee523a2206206994597C13D831ec7"), name: "Tether", symbol: "USDT", decimals: 6, type: .erc20)
        let trx = Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6)
        let shortfall = GemBalanceRequirement(required: 2, available: 1, shortfall: 1)

        for (error, asset, amount) in [
            (GemConfirmError.InsufficientNetworkFee(asset: eth.toGem(), requirement: nil), eth, 10),
            (.InsufficientBalance(asset: usdt.toGem(), requirement: shortfall), usdt, nil),
            (.InsufficientBalance(asset: trx.toGem(), requirement: shortfall), trx, nil),
        ] {
            let confirmation = GemConfirmationMock(current: .mock(transfer: .mock(inputType: .transfer(asset: asset.toGem()))))
            let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

            try model.onInfoAction(#require(confirmation.errorInfo(error: error)?.infoSheet.action))

            guard case let .getAsset(offered, acquire) = model.isPresentingSheet else {
                Issue.record("Expected getAsset sheet")
                return
            }
            #expect(offered.asset == asset)
            #expect(try offered.address == model.assetAcquisitionWallet.account(for: asset.chain).address)
            #expect(acquire.options == [.buy, .swap, .receive])
            #expect(acquire.buyAmount.map(Int.init) == amount, "only a fee sheet names the amount to buy")
        }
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
}
