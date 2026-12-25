// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import func Gemstone.amountForPercent
import class Gemstone.Config
import func Gemstone.formattedPercentage
import enum Gemstone.GemInfoTopic
import struct Gemstone.GemProviderRow
import enum Gemstone.GemSelectAssetType
import enum Gemstone.GemSlippageSelection
import struct Gemstone.GemSwapDetails
import enum Gemstone.GemSwapErrorDisplay
import struct Gemstone.GemSwapFirstQuoteWait
import struct Gemstone.GemSwapPairSelection
import enum Gemstone.GemSwapProviderAnswer
import struct Gemstone.GemSwapQuoteInput
import protocol Gemstone.GemSwapQuoteServiceProtocol
import struct Gemstone.GemSwapSession
import enum Gemstone.GemSwapSide
import struct Gemstone.GemSwapSideState
import struct Gemstone.GemSwapViewState
import func Gemstone.swapErrorDisplay
import enum Gemstone.SwapperError
import struct Gemstone.SwapperQuote
import enum Gemstone.SwapProvider
import GemstonePrimitives
import InfoSheet
import Localization
import Primitives
import PrimitivesComponents
import Store
import Style

@MainActor
@Observable
public final class SwapSceneViewModel {
    static let inputPercentSuggestions = Config.shared.getSwapConfig().amountPercentPresets.map {
        PercentageSuggestion(number: formattedPercentage(value: Double($0), style: .unsignedCompact))
    }

    public let wallet: Wallet

    public var session: GemSwapSession
    private var draftProvider: SwapProvider?
    @ObservationIgnored private var viewStateCache: (session: GemSwapSession, pay: AssetData?, receive: AssetData?, state: GemSwapViewState)?
    var quoteDataErrorAlert: AlertMessage?
    public var isPresentingInfoSheet: SwapSheetType?

    public let fromAssetQuery: ObservableQuery<AssetQueryOptional>
    public let toAssetQuery: ObservableQuery<AssetQueryOptional>

    var fromAsset: AssetData? {
        fromAssetQuery.value
    }

    var toAsset: AssetData? {
        toAssetQuery.value
    }

    var isPresentingPriceImpactConfirmation: SwapPriceImpactConfirmation?
    var pairSelectorModel: SwapPairSelectorViewModel

    var viewState: GemSwapViewState {
        let pay = fromAsset
        let receive = toAsset
        if let cache = viewStateCache, cache.session == session, cache.pay == pay, cache.receive == receive {
            return cache.state
        }
        let state = viewState(of: session)
        viewStateCache = (session, pay, receive, state)
        return state
    }

    public var detailsState: GemSwapViewState {
        guard let draftProvider else { return viewState }
        return viewState(of: session.onProviderSelected(provider: draftProvider))
    }

    public func providersState(_ state: GemSwapViewState) -> StateViewType<[GemProviderRow]> {
        switch state.quotesState {
        case .loading: .loading
        case let .failed(error): .error(error)
        case .quotes: .data(state.providers)
        case .empty: .noData
        }
    }

    var amountInputModel = InputValidationViewModel()
    var loadTrigger: SwapLoadTrigger?

    var selectedSlippage: GemSlippageSelection = .auto

    private let onSwap: TransferDataAction
    private let service: any GemSwapQuoteServiceProtocol

    public init(
        service: any GemSwapQuoteServiceProtocol,
        input: SwapInput,
        onSwap: TransferDataAction = nil,
    ) {
        let pairSelectorModel = input.pairSelector
        self.pairSelectorModel = pairSelectorModel
        self.service = service
        wallet = input.wallet

        fromAssetQuery = ObservableQuery(AssetQueryOptional(walletId: input.wallet.id, assetId: pairSelectorModel.fromAssetId), initialValue: nil)
        toAssetQuery = ObservableQuery(AssetQueryOptional(walletId: input.wallet.id, assetId: pairSelectorModel.toAssetId), initialValue: nil)
        self.onSwap = onSwap
        selectedSlippage = service.slippageBps().map { .manual(bps: $0) } ?? .auto
        session = service.newSession()
    }

    var title: String {
        Localized.Wallet.swap
    }

    var swapFromTitle: String {
        Localized.Swap.youPay
    }

    var swapToTitle: String {
        Localized.Swap.youReceive
    }

    var errorTitle: String {
        Localized.Errors.errorOccurred
    }

    var priceImpactWarningTitle: String {
        Localized.Swap.PriceImpactWarning.title
    }

    var swapDetails: GemSwapDetails? {
        viewState.details
    }

    var showsSwapDetails: Bool {
        viewState.showsDetails
    }

    var firstQuoteWait: GemSwapFirstQuoteWait? {
        viewState.firstQuoteWait
    }

    var showsSlippageIndicator: Bool {
        selectedSlippage.isCustom
    }

    var swapSlippageSceneViewModel: SwapSlippageSceneViewModel? {
        guard let fromAsset else { return nil }
        return SwapSlippageSceneViewModel(
            chain: fromAsset.asset.chain,
            slippage: selectedSlippage,
            onSelect: { [weak self] slippage in
                self?.onSelectSlippage(slippage)
            },
        )
    }

    var buttonViewModel: SwapButtonViewModel {
        SwapButtonViewModel(
            state: viewState,
            fromAsset: fromAsset,
            onAction: { Task { await self.onSelectActionButton() } },
        )
    }

    var isTransferDataLoading: Bool {
        viewState.isTransferLoading
    }

    var quoteError: GemSwapErrorDisplay? {
        guard case let .failed(error) = viewState.quotesState else { return nil }
        return error
    }

    var isReceiveFieldLoading: Bool {
        viewState.isReceiveLoading
    }

    var toValue: String {
        viewState.receiveAmount?.text() ?? ""
    }

    var assetIds: Set<AssetId> {
        Set([fromAsset?.asset.id, toAsset?.asset.id].compactMap(\.self))
    }

    var quoteErrorInfoAction: VoidAction {
        guard let topic = quoteError?.info() else {
            return nil
        }
        return VoidAction { [weak self] in
            self?.isPresentingInfoSheet = .info(InfoSheetModel(sheet: topic.infoSheet))
        }
    }

    func side(_ side: GemSwapSide) -> GemSwapSideState {
        switch side {
        case .pay: viewState.pay
        case .receive: viewState.receive
        }
    }

    public func selectAssetType(side: GemSwapSide) -> GemSelectAssetType {
        switch side {
        case .pay: .swapPay
        case .receive: .swapReceive(payAssetId: fromAsset?.asset.id)
        }
    }
}

// MARK: - Business Logic

extension SwapSceneViewModel {
    func suggestPair() async {
        guard
            pairSelectorModel.fromAssetId == nil || pairSelectorModel.toAssetId == nil,
            let pair = await service.suggestPair(payAssetId: pairSelectorModel.fromAssetId, receiveAssetId: pairSelectorModel.toAssetId)?.map()
        else { return }
        pairSelectorModel = pair
    }

    func load() async {
        guard session.refreshesQuotes(isScreenActive: true), let input = session.input else { return }
        await loadQuotes(input: input)
    }

    func onAppear() {
        session = session.onRefreshResumed()
    }

    func onFirstQuoteWait() async {
        guard let wait = viewState.firstQuoteWait else { return }
        try? await Task.sleep(for: .milliseconds(wait.milliseconds))
        guard !Task.isCancelled else { return }
        session = session.onFirstQuoteWaitEnded(request: wait.request)
    }

    func onChangePair(_ _: SwapPairSelectorViewModel, _ newModel: SwapPairSelectorViewModel) {
        fromAssetQuery.request.assetId = newModel.fromAssetId
        toAssetQuery.request.assetId = newModel.toAssetId
    }

    func onChangeFromValue(_: String, _: String) {
        updateSessionInput()
        if loadTrigger?.input == session.input {
            return
        }
        setLoadTrigger(isImmediate: false)
    }

    func onChangeFromAsset(old: AssetData?, new: AssetData?) {
        guard old?.asset.id != new?.asset.id else { return }

        amountInputModel.text = .empty
        updateSessionInput(amount: "")
        setLoadTrigger(isImmediate: true)
    }

    func onChangeToAsset(old: AssetData?, new: AssetData?) {
        guard old?.asset.id != new?.asset.id else { return }

        updateSessionInput()
        setLoadTrigger(isImmediate: true)
    }

    func onSelectFromMaxBalance() {
        onSelectPercent(100)
    }

    func onSelectPercent(_ percent: Int) {
        guard let fromAsset else { return }
        setFromValue(percent: percent, assetData: fromAsset)
        updateSessionInput()
        setLoadTrigger(isImmediate: true)
    }

    func onSelectSwapConfirmation(_ confirmation: SwapPriceImpactConfirmation) async {
        await swap(quote: confirmation.quote)
    }

    func onAssetIdsChange(assetIds: Set<AssetId>) async {
        for failure in await service.refreshPair(assetIds: Array(assetIds)) {
            debugLog("SwapScene pair refresh error: \(failure.step) \(failure.message)")
        }
    }

    func onSelectAssetPay() {
        isPresentingInfoSheet = .selectAsset(.pay)
    }

    func onSelectAssetReceive() {
        guard fromAsset != nil else { return }
        isPresentingInfoSheet = .selectAsset(.receive)
    }

    func onSelectSwapDetails() {
        draftProvider = nil
        isPresentingInfoSheet = .swapDetails
    }

    public func onSelectProvider(_ provider: SwapProvider) {
        draftProvider = provider
    }

    public func onConfirmSwapDetails() {
        if let draftProvider {
            session = session.onProviderSelected(provider: draftProvider)
        }
        isPresentingInfoSheet = nil
    }

    func onSelectSlippage(_ slippage: GemSlippageSelection) {
        guard slippage != selectedSlippage else { return }
        selectedSlippage = slippage
        do {
            try service.setSlippageBps(bps: slippage.bps)
        } catch {
            debugLog("set swap slippage error: \(error)")
        }
        updateSessionInput()
        setLoadTrigger(isImmediate: true)
    }

    public func onFinishAssetSelection(asset: Asset) {
        guard case let .selectAsset(side) = isPresentingInfoSheet else { return }
        let selection = GemSwapPairSelection(
            payAssetId: pairSelectorModel.fromAssetId,
            receiveAssetId: pairSelectorModel.toAssetId,
        ).selectAsset(side: side, assetId: asset.id)
        pairSelectorModel.fromAssetId = selection.payAssetId
        pairSelectorModel.toAssetId = selection.receiveAssetId
        isPresentingInfoSheet = nil
    }
}

// MARK: - Private

extension SwapSceneViewModel {
    private func viewState(of session: GemSwapSession) -> GemSwapViewState {
        session.viewState(pay: fromAsset?.toGem(), receive: toAsset?.toGem(), currency: service.getCurrency())
    }

    private func updateSessionInput(amount: String? = nil) {
        session = session.onInputChanged(
            amount: amount ?? amountInputModel.text,
            payAsset: fromAsset?.asset.toGem(),
            receiveAsset: toAsset?.asset.toGem(),
            availableValue: fromAsset?.balance.available ?? .zero,
            slippageBps: selectedSlippage.bps,
            format: NumberInput.format(),
        )
    }

    private func setFromValue(percent: Int, assetData: AssetData) {
        let value = amountForPercent(available: assetData.balance.available, percent: UInt32(percent))
        guard let text = NumberInput.format().inputText(value: value.description, decimals: UInt32(assetData.asset.decimals)) else { return }
        amountInputModel.text = text
    }

    private func setMinimumAmount() {
        guard let fromAsset, let text = session.minimumAmountText(payAsset: fromAsset.asset.toGem(), format: NumberInput.format()) else { return }
        amountInputModel.text = text
        updateSessionInput()
        setLoadTrigger(isImmediate: true)
    }

    private func setLoadTrigger(isImmediate: Bool) {
        guard let input = session.input else {
            loadTrigger = nil
            return
        }
        guard !isTransferDataLoading else { return }
        loadTrigger = SwapLoadTrigger(input: input, isImmediate: isImmediate)
    }

    private func swap(quote: SwapperQuote) async {
        if let topic = service.unavailableTopic() {
            isPresentingInfoSheet = .info(InfoSheetModel(sheet: topic.infoSheet))
            return
        }
        guard let started = session.startTransfer(quote: quote) else { return }
        let transfer = started.transferPhase
        session = started
        do {
            let transferData = try await service.transferData(quote: quote)
            guard session.transferPhase == transfer else { return }
            onSwap?(transferData)
            session = session.onTransferHandedOff(transfer: transfer)
        } catch {
            let quoteDataError = error as? SwapperError ?? .TransactionError(error.localizedDescription)
            session = session.onTransferFailed(transfer: transfer, error: quoteDataError)
            quoteDataErrorAlert = AlertMessage(title: errorTitle, error: swapErrorDisplay(error: quoteDataError, payAsset: fromAsset?.asset.toGem()))
        }
    }

    private func loadQuotes(input: GemSwapQuoteInput) async {
        guard !isTransferDataLoading else { return }
        session = session.onQuoteStart(request: input.request)
        do {
            let quoteProviders = try await service.quoteProviders(input: input)
            try Task.checkCancellation()
            session = session.onQuotesRequested(request: input.request, providers: quoteProviders.providers)
            await withTaskGroup(of: GemSwapProviderAnswer.self) { [service] group in
                for provider in quoteProviders.providers {
                    group.addTask { await service.quote(request: quoteProviders.request, provider: provider) }
                }
                for await answer in group {
                    guard !Task.isCancelled else {
                        group.cancelAll()
                        break
                    }
                    session = session.onProviderAnswer(request: input.request, answer: answer)
                }
            }
        } catch {
            guard !Task.isCancelled else { return }
            let quoteError = error as? SwapperError ?? .ComputeQuoteError(error.localizedDescription)
            session = session.onQuotesFailed(request: input.request, error: quoteError)
            debugLog("SwapScene get quotes error: \(error)")
        }
    }

    func onSelectActionButton() async {
        switch viewState.buttonAction {
        case .retryQuote:
            if let input = session.input {
                session = session.onRefreshRequested(request: input.request)
            }
            await load()
        case .insufficientBalance: break
        case .useMinimumAmount: setMinimumAmount()
        case .swap:
            guard let quote = viewState.quote else { return }
            if let warning = viewState.details?.priceImpactWarning {
                if let topic = service.unavailableTopic() {
                    isPresentingInfoSheet = .info(InfoSheetModel(sheet: topic.infoSheet))
                    return
                }
                isPresentingPriceImpactConfirmation = SwapPriceImpactConfirmation(warning: warning, quote: quote)
                return
            }
            await swap(quote: quote)
        }
    }
}
