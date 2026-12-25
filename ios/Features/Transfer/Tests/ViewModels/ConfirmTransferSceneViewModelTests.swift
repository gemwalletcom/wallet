// Copyright (c). Gem Wallet. All rights reserved.

import BigInt
import Components
import Foundation
import func Gemstone.addressCopy
import struct Gemstone.AssetPrice
import func Gemstone.confirmErrorInfo
import func Gemstone.feeAmount
import struct Gemstone.GemBalanceRequirement
import enum Gemstone.GemConfirmError
import struct Gemstone.GemConfirmFailure
import struct Gemstone.GemConfirmFee
import enum Gemstone.GemFeeRateKind
import enum Gemstone.GemListRow
import struct Gemstone.GemNetworkFeeChange
import struct Gemstone.GemTransferData
import struct Gemstone.PaymentInvoice
import struct Gemstone.PaymentVerification
import func Gemstone.walletRow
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
    @Test
    func selectingAnotherPaymentAssetReloadsWithIt() async {
        let invoice = PaymentInvoice.mock(link: .walletConnectPay(paymentId: "pay_123"), merchant: .mock(name: "Merchant", icon: "https://example.com/icon.png"), price: .mock(currency: "USD", amount: 0.30), quotes: [
            .mock(id: "option-ethereum", assetId: AssetId(chain: .ethereum), value: 1_000_000_000_000_000),
            .mock(id: "option-smartchain", assetId: AssetId(chain: .smartChain), value: 1_000_000_000_000_000),
        ])
        let bnb = GemTransferData.mock(inputType: .payment(asset: Primitives.Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18).toGem(), invoice: invoice, extra: .mock(data: Data("transaction".utf8))))
        let confirmation = GemConfirmationMock(
            state: .mock(fee: nil),
            load: .success(.mock(transfer: bnb, fee: .mock())),
            rows: { _ in [.paymentAsset(
                title: .payWith,
                symbol: "ETH",
                link: .enabled,
                assetIds: [Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).id, Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18).id],
            )] },
        )
        let model = ConfirmTransferSceneViewModel.mock(
            data: .mock(inputType: .payment(asset: Primitives.Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(), invoice: invoice, extra: .mock(data: Data("transaction".utf8)))),
            confirmation: confirmation,
        )
        model.state.screen = .mock(phase: .ready)
        model.onSelectPaymentAsset()
        guard case let .paymentAsset(selection)? = model.isPresentingSheet else {
            Issue.record("Expected the asset picker")
            return
        }
        #expect(selection == .payment(assetIds: [Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).id, Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18).id]))

        model.selectPaymentAsset(.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18))
        await model.load()

        #expect(model.isPresentingSheet == nil)
        #expect(confirmation.paymentAssetId == Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18).id)
        #expect(model.transfer.chain == .smartChain)
        #expect(model.state.fee != nil)
    }

    @Test
    func gatedPaymentAssetReplacesTheFeeRowAndOpensTheForm() async {
        let invoice = PaymentInvoice.mock(
            link: .walletConnectPay(paymentId: "pay_123"),
            merchant: .mock(name: "Merchant", icon: "https://example.com/icon.png"),
            price: .mock(currency: "USD", amount: 0.30),
            quotes: [.mock(id: "option-ethereum", assetId: AssetId(chain: .ethereum), value: 1_000_000_000_000_000), .mock(id: "option-smartchain", assetId: AssetId(chain: .smartChain), value: 1_000_000_000_000_000)],
            verification: PaymentVerification(url: "https://walletconnect.com/collect"),
        )
        let gated = GemTransferData.mock(inputType: .payment(asset: Primitives.Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18).toGem(), invoice: invoice, extra: .mock(data: Data("transaction".utf8))))
        let confirmation = GemConfirmationMock(state: .mock(fee: nil), load: .success(.mock(transfer: gated, fee: nil)))
        let model = ConfirmTransferSceneViewModel.mock(
            data: .mock(inputType: .payment(
                asset: Primitives.Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(),
                invoice: .mock(
                    link: .walletConnectPay(paymentId: "pay_123"),
                    merchant: .mock(name: "Merchant", icon: "https://example.com/icon.png"),
                    price: .mock(currency: "USD", amount: 0.30),
                    quotes: [.mock(id: "option-ethereum", assetId: AssetId(chain: .ethereum), value: 1_000_000_000_000_000)],
                ),
                extra: .mock(data: Data("transaction".utf8)),
            )),
            confirmation: confirmation,
        )

        model.selectPaymentAsset(.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18))
        await model.load()

        #expect(model.transfer.chain == .smartChain)
        #expect(model.sections.contains { $0.values.contains(.verification) })
        #expect(model.viewState.button.state == .disabled)

        model.onSelectVerification()

        guard case let .paymentVerification(url)? = model.isPresentingSheet else {
            Issue.record("Expected the verification sheet")
            return
        }
        #expect(url.absoluteString == "https://walletconnect.com/collect")
    }

    @Test
    func failedPaymentAssetSwitchShowsTheErrorOnTheAssetItBelongsTo() async {
        let invoice = PaymentInvoice.mock(link: .walletConnectPay(paymentId: "pay_123"), merchant: .mock(name: "Merchant", icon: "https://example.com/icon.png"), price: .mock(currency: "USD", amount: 0.30), quotes: [
            .mock(id: "option-smartchain", assetId: AssetId(chain: .smartChain), value: 1_000_000_000_000_000),
            .mock(id: "option-ethereum", assetId: AssetId(chain: .ethereum), value: 1_000_000_000_000_000),
        ])
        let shown = GemTransferData.mock(inputType: .payment(asset: Primitives.Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18).toGem(), invoice: invoice, extra: .mock(data: Data("transaction".utf8))))
        let picked = GemTransferData.mock(inputType: .payment(asset: Primitives.Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(), invoice: invoice, extra: .mock(data: Data("transaction".utf8))))
        let confirmation = GemConfirmationMock(state: .mock(transfer: shown, fee: nil), load: .failure(GemConfirmError.Load(msg: "gateway")), selection: picked)
        let model = ConfirmTransferSceneViewModel.mock(data: shown, confirmation: confirmation)

        model.selectPaymentAsset(.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18))
        await model.load()

        #expect(model.transfer.chain == .ethereum, "the header follows the asset the load failed for")
        #expect(model.state.load != nil, "a failed load keeps what the screen already showed")
        #expect(model.state.screen.failure?.stage == .load)
    }

    @Test
    func loadSupersededByANewerLoadShowsNoError() async {
        let model = ConfirmTransferSceneViewModel.mock(load: .failure(GemConfirmError.Cancelled))

        await model.load()

        #expect(model.state.screen.failure == nil)
    }

    @Test
    func selectingTheSamePaymentAssetOnlyClosesTheSheet() async {
        let invoice = PaymentInvoice.mock(
            link: .walletConnectPay(paymentId: "pay_123"),
            merchant: .mock(name: "Merchant", icon: "https://example.com/icon.png"),
            price: .mock(currency: "USD", amount: 0.30),
            quotes: [.mock(id: "option-smartchain", assetId: AssetId(chain: .smartChain), value: 1_000_000_000_000_000)],
        )
        let data = GemTransferData.mock(inputType: .payment(
            asset: Primitives.Asset.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18).toGem(),
            invoice: invoice,
            extra: .mock(data: Data("transaction".utf8)),
        ))
        let model = ConfirmTransferSceneViewModel.mock(
            data: data,
            confirmation: GemConfirmationMock(state: .mock(transfer: data, fee: nil), load: .success(.mock(transfer: data, fee: .mock())), changesPaymentAsset: false),
        )
        await model.load()
        model.onSelectPaymentAsset()

        model.selectPaymentAsset(.mock(id: .mock(chain: .smartChain), name: "BNB", symbol: "BNB", decimals: 18))

        #expect(model.isPresentingSheet == nil)
        #expect(model.state.fee != nil)
    }

    @Test
    func recipientNameItemModel() async {
        let address = "bc1qml9s2f9k8wc0882x63lyplzp97srzg2c39fyaw"
        let model = ConfirmTransferSceneViewModel.mock(
            data: .mock(
                inputType: .transfer(asset: Primitives.Asset.mock().toGem()),
                recipient: .mock(address: address),
            ),
            load: .success(.mock(addressName: Primitives.AddressName.mock(chain: .bitcoin, address: address, name: "Bitcoin").toGem())),
        )
        await model.load()
        let recipientItem = model.itemModel(for: .row(1))

        if case let .recipient(row) = recipientItem {
            #expect(row.address == address)
            #expect(row.text.text == "Bitcoin")
        } else {
            Issue.record("Expected recipient item model")
        }
    }

    @Test
    func networkFeeItemModel() async throws {
        let fee = GemConfirmFee.mock(
            value: 1,
            formatted: feeAmount(asset: Primitives.Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(), value: 1, price: nil, currency: Primitives.Currency.usd.toGem()),
            amount: .amount(amount: .mock(value: 1, networkFee: 1)),
        )
        let confirmation = GemConfirmationMock(state: .mock(fee: fee), feeRates: .mock(
            rows: [.mock(kind: .priority(priority: .normal), isSelected: true)],
            showsOptions: false,
            unitType: .gwei,
            unitDecimals: 9,
            selected: .regular(gasPrice: 20),
            normal: .regular(gasPrice: 20),
        ))
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)

        model.state = .mock(screen: .mock(phase: .failed, failure: GemConfirmFailure(stage: .load, error: .Load(msg: "test"))))
        let errorFeeItem = model.itemModel(for: .networkFee)

        if case let .networkFee(listItem, link) = errorFeeItem {
            #expect(listItem.subtitle == "-")
            #expect(listItem.subtitleExtra == nil)
            #expect(link == .enabled)
        } else {
            Issue.record("Expected network fee item model for error state")
        }

        _ = try await confirmation.state()
        model.state = .mock(load: .mock(fee: fee), screen: .mock(phase: .ready, hasFee: true))
        let loadedFeeItem = model.itemModel(for: .networkFee)

        if case let .networkFee(listItem, link) = loadedFeeItem {
            #expect(listItem.subtitle != nil)
            #expect(link == .enabled)
        } else {
            Issue.record("Expected network fee item model with loaded fee")
        }
    }

    @Test
    func networkFeeStaysSelectableWhileReloading() {
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(feeRates: .mock(
            rows: [.mock(kind: .priority(priority: .normal), isSelected: true), .mock(kind: .priority(priority: .fast), isSelected: false)],
            showsOptions: true,
            unitType: .gwei,
            unitDecimals: 9,
            selected: .regular(gasPrice: 20),
            normal: .regular(gasPrice: 20),
        )))

        model.state = .mock(load: .mock())
        let reloadingFeeItem = model.itemModel(for: .networkFee)

        if case let .networkFee(listItem, link) = reloadingFeeItem {
            #expect(listItem.subtitle == nil)
            #expect(listItem.hasSubtitlePlaceholder)
            #expect(link == .enabled)
        } else {
            Issue.record("Expected network fee item model while reloading")
        }
    }

    @Test
    func aFeeChangeAndARefreshEachLeaveOneConsistentViewState() async {
        let confirmation = GemConfirmationMock(feeRates: .mock(
            rows: [.mock(kind: .priority(priority: .normal), isSelected: true), .mock(kind: .priority(priority: .fast), isSelected: false)],
            showsOptions: true,
            unitType: .gwei,
            unitDecimals: 9,
            selected: .regular(gasPrice: 20),
            normal: .regular(gasPrice: 20),
        ))
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmation)
        let expected = { confirmation.viewState(screen: model.state.screen) }

        model.changeFee(GemNetworkFeeChange(selection: .priority(priority: .fast)))
        #expect(model.viewState == expected())

        await model.load()
        #expect(model.viewState == expected())
    }

    @Test
    func loadAfterFeeChangeReplacesTheSceneWithTheServiceAnswer() async {
        let kinds: [GemFeeRateKind] = [.priority(priority: .normal), .priority(priority: .fast)]
        let warning: GemListRow = .notice(title: .warning, message: .externallyOwnedSpenderWarning, kind: .warning, info: nil)
        let model = ConfirmTransferSceneViewModel.mock(confirmation: GemConfirmationMock(
            feeRates: .mock(rows: [
                .mock(kind: .priority(priority: .normal), isSelected: true),
                .mock(kind: .priority(priority: .fast), isSelected: false),
            ], showsOptions: true, unitType: .gwei, unitDecimals: 9, selected: .regular(gasPrice: 20), normal: .regular(gasPrice: 20)),
            warnings: [warning],
        ))

        #expect(model.simulationWarnings == [warning], "the request's warnings show before the load")

        await model.load()
        #expect(model.feeModel.feeRateRows.map(\.kind) == kinds)

        model.changeFee(GemNetworkFeeChange(selection: .priority(priority: .fast)))
        await model.load()

        #expect(model.simulationWarnings.isEmpty)
        #expect(model.feeModel.feeRateRows.map(\.kind) == kinds)
    }

    @Test
    func reloadKeepsTheLoadedFeeRowUntilTheConfirmationAnswers() async {
        let confirmationMock = GemConfirmationMock(
            state: .mock(fee: nil),
            load: .success(.mock(fee: .mock())),
            feeRates: .mock(
                rows: [.mock(kind: .priority(priority: .normal), isSelected: true), .mock(kind: .priority(priority: .fast), isSelected: false)],
                showsOptions: true,
                unitType: .gwei,
                unitDecimals: 9,
                selected: .regular(gasPrice: 20),
                normal: .regular(gasPrice: 20),
            ),
        )
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmationMock)
        await model.load()

        await confirmation { reloading in
            confirmationMock.onLoad = {
                let feeItem = model.itemModel(for: .networkFee)
                guard case let .networkFee(listItem, link) = feeItem else { return }
                #expect(model.state.screen.phase == .loading)
                #expect(model.state.fee != nil)
                #expect(listItem.hasSubtitlePlaceholder)
                #expect(link == .enabled)
                reloading()
            }
            await model.load()
        }
        #expect(model.feeModel.feeRateRows.count == 2)
    }

    @Test
    func openFeeSheetFollowsTheLoadedFee() async {
        let confirmationMock = GemConfirmationMock(state: .mock(fee: nil), load: .success(.mock(fee: .mock())), feeRates: .mock())
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmationMock)
        #expect(model.feeModel.feeListItem.subtitle == nil)

        await confirmation { changed in
            withObservationTracking { _ = model.feeModel } onChange: { changed() }
            await model.load()
        }
        #expect(model.feeModel.feeListItem.subtitle != nil)
    }

    @Test
    func firstLoadShowsTheScreenBeforeThePreloadArrives() async {
        let confirmationMock = GemConfirmationMock(
            state: .mock(addressName: Primitives.AddressName.mock(name: "vitalik.eth").toGem(), fee: nil),
            load: .success(.mock(addressName: Primitives.AddressName.mock(name: "vitalik.eth").toGem(), fee: .mock())),
        )
        let model = ConfirmTransferSceneViewModel.mock(confirmation: confirmationMock)

        await confirmation { preloading in
            confirmationMock.onLoad = {
                #expect(model.state.screen.phase == .loading)
                #expect(model.state.load?.addressName?.name == "vitalik.eth")
                preloading()
            }
            await model.load()
        }
        #expect(model.state.fee != nil)
        #expect(model.state.load?.addressName?.name == "vitalik.eth")
    }

    @Test
    func unexpectedLoadErrorShowsTheError() async {
        let model = ConfirmTransferSceneViewModel.mock(load: .failure(AnyError("panic")))

        await model.load()

        #expect(model.state.screen.phase == .failed)
        #expect(model.state.screen.failure?.stage == .load)
    }

    @Test(.timeLimit(.minutes(1)))
    func unexpectedSubmitErrorShowsTheError() async {
        let model = ConfirmTransferSceneViewModel.mock(execute: .failure(AnyError("panic")))
        await model.load()

        model.onSelectConfirm()
        while model.state.screen.phase != .ready || model.isPresentingAlertMessage == nil {
            await withCheckedContinuation { changed in
                withObservationTracking { _ = model.state } onChange: { changed.resume() }
            }
        }

        #expect(model.isPresentingAlertMessage != nil)
        #expect(model.state.fee != nil, "a failed send keeps the loaded fee on screen")
        #expect(model.state.screen.action() == .execute, "the next Confirm sends again without reloading")
    }

    @Test
    func loadIgnoresErrorAfterCancellation() async {
        let model = ConfirmTransferSceneViewModel.mock(
            load: .failure(AnyError("network")),
        )

        let task = Task { await model.load() }
        task.cancel()
        await task.value

        #expect(model.state.screen.phase == .loading)
    }

    @Test
    func sectionsStructure() {
        let model = ConfirmTransferSceneViewModel.mock()
        let sections = model.sections

        #expect(sections.map(\.id) == ["header", "details", "fee"], "no error section until a load fails")

        #expect(sections[0].values == [.header])
        #expect(sections[1].values == [.row(0), .row(1), .row(2), .details], "a send on a chain without memos has no app or memo row")
        #expect(sections[2].values == [.networkFee])
    }

    @Test
    func walletConnectSectionsStructure() async {
        let rows = [
            GemListRow.field(
                title: .rowTitle(title: .contract),
                value: .address(text: "0x1111...1111", copy: addressCopy(chain: Chain.ethereum.rawValue, address: "0x1111111111111111111111111111111111111111"), explorer: BlockExplorerLink.mock().toGem(), menu: []),
            ),
            GemListRow.field(title: .rowTitle(title: .method), value: .text(text: "Approve")),
        ]
        let model = ConfirmTransferSceneViewModel.mock(
            data: .mock(inputType: .generic(
                asset: Primitives.Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(),
                metadata: Primitives.ApplicationMetadata.mock().toGem(),
                extra: .mock(to: "0x1111111111111111111111111111111111111111"),
            )),
            load: .success(.mock(
                simulation: .mock(
                    warnings: [.notice(title: .unlimitedApproval, message: .unlimitedApprovalWarning, kind: .warning, info: nil)],
                    simulation: .mock(primaryFields: rows),
                ),
            )),
            rows: { _ in
                [
                    .row(row: .app(title: .app, name: "Gem Wallet", iconUrl: nil, menu: [])),
                    .row(row: .wallet(
                        title: .wallet,
                        wallet: walletRow(wallet: Wallet.mock().toGem()),
                        menu: [.copy(copy: addressCopy(chain: Chain.ethereum.rawValue, address: "0x1"))],
                        action: nil,
                    )),
                    .row(row: .network(title: .network, chain: Chain.ethereum.rawValue, name: "Ethereum")),
                ]
            },
        )
        await model.load()
        let sections = model.sections

        #expect(sections.map(\.id) == ["header", "details", "warnings", "payload", "fee"])

        #expect(sections[1].values == [.row(0), .row(1), .row(2)])
        #expect(sections[2].values == [.warnings])
        #expect(sections[3].values == [.payload])
    }

    @Test
    func buttonDisabledWithCriticalWarnings() async {
        let model = ConfirmTransferSceneViewModel.mock(
            load: .success(.mock(
                simulation: .mock(simulation: .mock(hasCriticalWarning: true)),
            )),
        )
        await model.load()

        #expect(model.viewState.button.state == .disabled)
    }

    @Test
    func scanTransactionMaliciousError() {
        let model = ConfirmTransferSceneViewModel.mock()
        model.onSelectListError(error: .ScanMalicious)

        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected maliciousTransaction sheet")
            return
        }
        #expect(sheet.title == .maliciousTransaction)
    }

    @Test
    func maliciousRecipientLoadOpensItsSheet() async {
        let model = ConfirmTransferSceneViewModel.mock(load: .failure(GemConfirmError.ScanMalicious))

        await model.load()

        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected maliciousTransaction sheet")
            return
        }
        #expect(sheet.title == .maliciousTransaction)
    }

    @Test
    func scanTransactionMemoRequiredError() {
        let model = ConfirmTransferSceneViewModel.mock()
        model.onSelectListError(error: .ScanMemoRequired(symbol: "BTC"))

        guard case let .info(sheet) = model.isPresentingSheet else {
            Issue.record("Expected memoRequired sheet")
            return
        }
        #expect(sheet.description == .memoRequired(symbol: "BTC"))
    }

    @Test
    func aRefreshThatFindsTheSameProblemLeavesTheDismissedSheetClosed() async {
        let required = BigInt(21_000_000_000_000)
        let problem = GemConfirmError.InsufficientNetworkFee(
            asset: Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(),
            requirement: GemBalanceRequirement(required: required, available: 0, shortfall: required),
        )
        let model = ConfirmTransferSceneViewModel.mock(load: .success(.mock(fee: .mock(amount: .error(error: problem)))))

        await model.load()
        guard case .info = model.isPresentingSheet else {
            Issue.record("Expected the insufficient network fee sheet")
            return
        }

        model.isPresentingSheet = nil
        await model.load()
        #expect(model.isPresentingSheet == nil)
    }

    @Test
    func insufficientNetworkFeeErrorShowsRequiredAmount() {
        let model = ConfirmTransferSceneViewModel.mock()
        let required = BigInt(21_000_000_000_000)
        model.onSelectListError(error: .InsufficientNetworkFee(
            asset: Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(),
            requirement: GemBalanceRequirement(required: required, available: 0, shortfall: required),
        ))

        guard case let .info(sheet) = model.isPresentingSheet, case let .insufficientNetworkFeeBalance(required, _, _, shortfall) = sheet.description else {
            Issue.record("Expected insufficientNetworkFee sheet")
            return
        }
        #expect(required?.amount.value == 0.000021)
        #expect(shortfall?.value == 0.000021)
    }

    @Test
    func insufficientNetworkFeeActionOffersEveryWayToGetTheCoin() {
        let model = ConfirmTransferSceneViewModel.mock()
        model.onSelectListError(error: .InsufficientNetworkFee(asset: Asset.mock(id: .mock(chain: .ethereum), name: "Ethereum", symbol: "ETH", decimals: 18).toGem(), requirement: nil))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action else {
            Issue.record("Expected insufficientNetworkFee sheet")
            return
        }

        model.onInfoAction(action)

        guard case let .getAsset(_, acquire) = model.isPresentingSheet else {
            Issue.record("Expected getAsset sheet")
            return
        }
        #expect(acquire.options == [.buy, .swap, .receive])
        #expect(acquire.buyAmount == 10, "a fee sheet buys the small fee amount Core names, not the default buy amount")
        #expect(acquire.swapPair.payAssetId == nil, "the swap picks a pay asset that can cover its own fee")
    }

    @Test
    func tronInsufficientBalanceActionShowsGetOptions() {
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: Primitives.Asset.mock(
            id: .mock(chain: .tron, tokenId: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
            name: "Tether USD",
            symbol: "USDT",
            decimals: 6,
            type: .trc20,
        ).toGem())))
        model.onSelectListError(error: .InsufficientBalance(
            asset: Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).toGem(),
            requirement: GemBalanceRequirement(required: 36_798_300, available: 36_070_000, shortfall: 728_300),
        ))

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
        #expect(asset.id == Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).id)
        #expect(acquire.buyAmount == nil)
    }

    @Test
    func tronTokenInsufficientBalancePreservesAsset() {
        let asset = Asset.mock(id: .mock(chain: .tron, tokenId: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"), name: "Tether USD", symbol: "USDT", decimals: 6, type: .trc20)
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: asset.toGem())))
        model.onSelectListError(error: .InsufficientBalance(asset: asset.toGem(), requirement: GemBalanceRequirement(required: 2, available: 1, shortfall: 1)))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action else {
            Issue.record("Expected balanceRequired sheet")
            return
        }
        model.onInfoAction(action)

        guard case let .getAsset(sheetAsset, acquire) = model.isPresentingSheet else {
            Issue.record("Expected getAsset sheet")
            return
        }
        #expect(sheetAsset.id == asset.id)
        #expect(model.assetAddress(sheetAsset).asset.id == asset.id)
        #expect(acquire.buyAmount == nil)
    }

    @Test
    func insufficientBalanceActionUsesErrorAsset() {
        let asset = Asset.mock(id: .mock(chain: .ethereum, tokenId: "0xdAC17F958D2ee523a2206206994597C13D831ec7"), name: "Tether", symbol: "USDT", decimals: 6, type: .erc20)
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: asset.toGem())))
        model.onSelectListError(error: .InsufficientBalance(asset: asset.toGem(), requirement: GemBalanceRequirement(required: 2, available: 1, shortfall: 1)))

        guard case let .info(sheet) = model.isPresentingSheet, let action = sheet.action else {
            Issue.record("Expected balanceRequired sheet")
            return
        }
        model.onInfoAction(action)

        guard case let .getAsset(sheetAsset, acquire) = model.isPresentingSheet else {
            Issue.record("Expected getAsset sheet")
            return
        }
        #expect(sheetAsset.id == asset.id)
        #expect(acquire.buyAmount == nil)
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
    func tronInsufficientNetworkFeeUsesFeeAsset() {
        let model = ConfirmTransferSceneViewModel.mock(data: .mock(inputType: .transfer(asset: Primitives.Asset.mock(
            id: .mock(chain: .tron, tokenId: "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t"),
            name: "Tether USD",
            symbol: "USDT",
            decimals: 6,
            type: .trc20,
        ).toGem())))
        model.onSelectListError(error: .InsufficientNetworkFee(asset: Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).toGem(), requirement: nil))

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
        #expect(asset.id == Asset.mock(id: .mock(chain: .tron), name: "TRON", symbol: "TRX", decimals: 6).id)
        #expect(acquire.buyAmount != nil)
    }
}
