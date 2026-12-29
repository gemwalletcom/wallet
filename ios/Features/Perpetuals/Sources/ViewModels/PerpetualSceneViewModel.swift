// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import enum Gemstone.GemAmountRequest
import enum Gemstone.GemInfoTopic
import struct Gemstone.GemLeverageSelection
import struct Gemstone.GemListWindow
import enum Gemstone.GemPerpetualButton
import struct Gemstone.GemPerpetualDetails
import protocol Gemstone.GemPerpetualDetailsServiceProtocol
import enum Gemstone.GemPerpetualPositionKind
import struct Gemstone.GemPickerOption
import struct Gemstone.GemTransactionRow
import GemstonePrimitives
import GemstoneServices
import InfoSheet
import Primitives
import PrimitivesComponents
import Store
import SwiftUI

@Observable
@MainActor
public final class PerpetualSceneViewModel {
    private let service: any GemPerpetualDetailsServiceProtocol
    private let observerService: any PerpetualObservable
    private let onTransferData: TransferDataAction
    private let onPerpetualPosition: ((GemAmountRequest) -> Void)?

    public let wallet: Wallet
    let asset: Asset

    public let positionsQuery: ObservableQuery<PerpetualPositionsQuery>
    public let perpetualQuery: ObservableQuery<PerpetualQuery>
    public let transactionsQuery: ObservableQuery<MappedQuery<TransactionsQuery, [ListSection<GemTransactionRow>]>>

    public var positions: [PerpetualPositionData] {
        positionsQuery.value
    }

    var perpetualData: PerpetualData {
        perpetualQuery.value.data
    }

    private var hasMarket: Bool {
        perpetualQuery.value != .empty
    }

    var transactionSections: [ListSection<GemTransactionRow>] {
        transactionsQuery.value
    }

    let chart: PerpetualChartViewModel

    private var transactionsWindow: GemListWindow = .transactions

    public var isPresentingInfoSheet: InfoSheetModel?
    public var isPresentingModifyAlert: Bool?
    public var isPresentingAutoclose: PerpetualPositionData?
    var isPresentingLeverage: GemLeverageSelection?

    public init(
        wallet: Wallet,
        asset: Asset,
        service: any GemPerpetualDetailsServiceProtocol,
        observerService: any PerpetualObservable,
        onTransferData: TransferDataAction = nil,
        onPerpetualPosition: ((GemAmountRequest) -> Void)? = nil,
    ) {
        self.wallet = wallet
        self.asset = asset
        self.service = service
        self.observerService = observerService
        chart = PerpetualChartViewModel(service: service, observerService: observerService, walletId: wallet.id, asset: asset)
        self.onTransferData = onTransferData
        self.onPerpetualPosition = onPerpetualPosition

        positionsQuery = ObservableQuery(PerpetualPositionsQuery(walletId: wallet.id, filter: .assetId(asset.id)), initialValue: [])
        perpetualQuery = ObservableQuery(PerpetualQuery(assetId: asset.id), initialValue: .empty)
        transactionsQuery = ObservableQuery(
            MappedQuery(
                TransactionsQuery.perpetualScene(walletId: wallet.id, assetId: asset.id, types: GemConstants.perpetualActivityTypes, limit: GemListWindow.transactions.limit),
                transform: transactionListSections,
            ),
            initialValue: [],
        )
    }

    var details: GemPerpetualDetails {
        service.details(
            walletId: wallet.id,
            perpetual: perpetual.toGem(),
            asset: asset.toGem(),
            positions: positions.map { $0.position.toGem() },
            associatedAssets: perpetualQuery.value.associatedAssets.map { $0.toGem() },
        )
    }

    var modifyTitle: String {
        GemPerpetualButton.modify.title
    }

    public func onSelectButton(_ button: GemPerpetualButton) {
        switch button {
        case .long, .short, .modify, .increase, .reduce, .leverage:
            if let topic = service.unavailableTopic() {
                isPresentingInfoSheet = InfoSheetModel(sheet: topic.infoSheet)
                return
            }
        case .close: break
        }

        switch button {
        case .long: onOpenLongPosition()
        case .short: onOpenShortPosition()
        case .modify: onModifyPosition()
        case .close: onClosePosition()
        case .increase: onIncreasePosition()
        case .reduce: onReducePosition()
        case .leverage: onSelectLeverage()
        }
    }

    public var perpetual: Perpetual {
        perpetualData.perpetual
    }

    func positionData(_ details: GemPerpetualDetails) -> PerpetualPositionData? {
        details.position.map { PerpetualPositionData(perpetual: perpetual, asset: asset, position: $0.toPrimitives()) }
    }
}

// MARK: - Actions

public extension PerpetualSceneViewModel {
    func onTransactionsEndReached() {
        transactionsWindow = transactionsWindow.onEndReached(rowCount: transactionSections.rowCount())
        transactionsQuery.setLimit(transactionsWindow.limit)
    }

    func load() async {
        async let refresh: () = refreshStored()
        async let refreshCandlesticks: () = chart.refresh(perpetual: perpetual)
        _ = await (refresh, refreshCandlesticks)
    }

    func observeMarket() async {
        guard hasMarket else { return }
        let perpetual = perpetual
        let market = service.marketSubscription(perpetual: perpetual.toGem())
        observerService.subscribe(market)
        async let loaded: () = load()
        await chart.observe(perpetual: perpetual)
        observerService.unsubscribe(market)
        await loaded
    }

    func onScenePhaseChange(_: ScenePhase, _ newPhase: ScenePhase) {
        switch newPhase {
        case .active:
            Task { await load() }
        case .inactive, .background: break
        @unknown default: break
        }
    }

    func onPeriodChange(_ oldPeriod: ChartPeriod, _ newPeriod: ChartPeriod) {
        chart.onPeriodChange(perpetual: perpetual, from: oldPeriod, to: newPeriod)
        Task { await chart.loadCandles(perpetual: perpetual) }
    }

    func onInfo(_ topic: GemInfoTopic) {
        isPresentingInfoSheet = InfoSheetModel(sheet: topic.infoSheet)
    }

    func onSelectAutoclose() {
        isPresentingAutoclose = positionData(details)
    }

    func onModifyPosition() {
        isPresentingModifyAlert = true
    }

    func onClosePosition() {
        do {
            try onTransferData?(service.closeTransfer(perpetual: perpetual.toGem(), asset: asset.toGem(), position: details.position))
        } catch {
            isPresentingInfoSheet = InfoSheetModel(error: error)
        }
    }

    func onOpenLongPosition() {
        onPositionAction(.open(direction: PerpetualDirection.long.toGem()))
    }

    func onOpenShortPosition() {
        onPositionAction(.open(direction: PerpetualDirection.short.toGem()))
    }

    func onIncreasePosition() {
        isPresentingModifyAlert = nil
        onPositionAction(.increase)
    }

    func onReducePosition() {
        isPresentingModifyAlert = nil
        onPositionAction(.reduce)
    }

    func onSelectLeverage() {
        isPresentingModifyAlert = nil
        do {
            isPresentingLeverage = try service.leverageSelection(perpetual: perpetual.toGem(), position: details.position)
        } catch {
            isPresentingInfoSheet = InfoSheetModel(error: error)
        }
    }

    func onFinishLeverage(_ options: [GemPickerOption]) {
        isPresentingLeverage = nil
        guard let option = options.first else { return }
        do {
            if let transferData = try service.leverageTransfer(perpetual: perpetual.toGem(), asset: asset.toGem(), position: details.position, leverage: option.value) {
                onTransferData?(transferData)
            }
        } catch {
            isPresentingInfoSheet = InfoSheetModel(error: error)
        }
    }

    func onAutocloseComplete() {
        isPresentingAutoclose = nil
    }
}

// MARK: - Private

private extension PerpetualSceneViewModel {
    func onPositionAction(_ kind: GemPerpetualPositionKind) {
        do {
            let request = try service.positionRequest(perpetual: perpetual.toGem(), asset: asset.toGem(), position: details.position, kind: kind, format: NumberInput.format())
            onPerpetualPosition?(request)
        } catch {
            isPresentingInfoSheet = InfoSheetModel(error: error)
        }
    }

    func refreshStored() async {
        for failure in await service.refresh(assetId: asset.id) {
            debugLog("perpetual scene refresh error: \(failure.step) \(failure.message)")
        }
    }
}
