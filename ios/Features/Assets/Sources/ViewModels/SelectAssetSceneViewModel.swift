// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import func Gemstone.addressCopy
import struct Gemstone.GemAssetSection
import protocol Gemstone.GemAssetSelectionServiceProtocol
import struct Gemstone.GemAssetsFilterSession
import struct Gemstone.GemAssetsFilterView
import struct Gemstone.GemCopy
import struct Gemstone.GemPaymentRecipient
import protocol Gemstone.GemPaymentServiceProtocol
import protocol Gemstone.GemRecentActivityServiceProtocol
import struct Gemstone.GemSelectAssetFlow
import enum Gemstone.GemSelectAssetType
import struct Gemstone.GemSelectAssetView
import struct Gemstone.GemSelectAssetWalletFlow
import enum Gemstone.GemServiceError
import GemstonePrimitives
import GemstoneServices
import Localization
import Primitives
import PrimitivesComponents
import Store
import SwiftUI

@Observable
@MainActor
public final class SelectAssetSceneViewModel {
    private let service: any GemAssetSelectionServiceProtocol
    private let paymentService: any GemPaymentServiceProtocol
    let selectType: GemSelectAssetType
    private let recipient: GemPaymentRecipient?
    let flow: GemSelectAssetFlow
    private let walletFlow: GemSelectAssetWalletFlow

    public let wallet: Wallet

    var state: StateViewType<[AssetBasic]> = .noData
    var searchableQuery: String = .empty

    public let assetsQuery: ObservableQuery<AssetsQuery>
    public let recentModel: RecentAssetsViewModel
    var assets: [AssetData] {
        assetsQuery.value
    }

    var copyToast: GemCopy?
    var isPresentingToastMessage: ToastMessage?

    public var isPresentingAddToken: Bool = false
    public var route: SelectAssetRoute?

    private var filterSession: GemAssetsFilterSession
    private var filterDraft: GemAssetsFilterSession
    public private(set) var filterView: GemAssetsFilterView
    public var onSelectAssetAction: AssetAction

    public init(
        wallet: Wallet,
        selectType: GemSelectAssetType,
        recipient: GemPaymentRecipient? = .none,
        service: any GemAssetSelectionServiceProtocol,
        paymentService: any GemPaymentServiceProtocol,
        recentAssetsService: any GemRecentActivityServiceProtocol,
        selectAssetAction: AssetAction = .none,
        chains: [Chain] = [],
    ) {
        self.service = service
        self.paymentService = paymentService
        self.wallet = wallet
        self.selectType = selectType
        self.recipient = recipient
        let walletFlow = service.walletFlow(selectType: selectType, wallet: wallet.toGem())
        self.walletFlow = walletFlow
        flow = walletFlow.flow
        onSelectAssetAction = selectAssetAction

        let filterSession = flow.filterSession(chains: chains.map(\.rawValue))
        let filterView = filterSession.viewState()
        self.filterSession = filterSession
        filterDraft = filterSession
        self.filterView = filterView
        let filters = filterView.filters.map { $0.map() }

        assetsQuery = ObservableQuery(AssetsQuery(walletId: wallet.id, scope: flow.requestScope, filters: filters, limit: GemConstants.assetResultsLimit), initialValue: [])
        recentModel = RecentAssetsViewModel(
            walletId: wallet.id,
            types: flow.recentActivityTypes().map { $0.toPrimitives() },
            filters: filters,
            service: recentAssetsService,
        )
    }

    var title: String {
        flow.title.text
    }

    var view: GemSelectAssetView {
        flow.view(
            assetIds: assets.map(\.asset.id),
            pinnedAssetIds: assets.filter(\.metadata.isPinned).map(\.asset.id),
            isSearching: state.isLoading,
        )
    }

    func assets(_ section: GemAssetSection) -> [AssetData] {
        assets.assets(ids: section.assetIds)
    }

    var assetsTitle: String {
        flow.assetsSection.text
    }

    public var showAddToken: Bool {
        walletFlow.showsAddToken
    }

    public var emptyModel: EmptyStateViewModel {
        EmptyStateViewModel(state: walletFlow.emptyState) { [weak self] action in
            switch action {
            case .addCustomToken: self?.onSelectAddCustomToken()
            case .buy, .swap, .receive, .manageTokenList, .clearFilters: break
            }
        }
    }

    public var showFilter: Bool {
        walletFlow.showsChainFilter
    }

    var filterDraftView: GemAssetsFilterView {
        filterDraft.viewState()
    }

    var hasBalance: Bool {
        get { filterDraftView.hasBalance }
        set { filterDraft = filterDraft.onBalance(hasBalance: newValue) }
    }

    var networksModel: SelectableListViewModel<Chain> {
        SelectableListViewModel(
            networks: .data(.plain(walletFlow.chains.map { Chain(core: $0) })),
            selectedItems: filterDraftView.selectedChains.map { Chain(core: $0) },
            selectionType: .multiSelection,
        )
    }

    var isNetworkSearchEnabled: Bool {
        flow.networkSearch
    }

    var showRecents: Bool {
        flow.showsRecents(isSearching: !searchableQuery.isEmpty, hasRecents: recentModel.hasAssets)
    }

    var assetItems: ListAssetItemsViewModel {
        ListAssetItemsViewModel(currency: service.getCurrency().toPrimitives(), rowStyle: flow.rowStyle)
    }
}

// MARK: - Business Logic

extension SelectAssetSceneViewModel {
    func selectAsset(asset: Asset) {
        recordSelection(asset: asset)
        onSelectAssetAction?(asset)
    }

    func search(query: String) async {
        switch flow.searchStep(query: query) {
        case .idle: break
        case let .search(query): await searchAssets(query: query)
        }
    }

    func setAssetEnabled(assetId: AssetId, enabled: Bool) async {
        switch flow.rowAction {
        case .toggle:
            do {
                try await service.setAssetsEnabled(assetIds: [assetId], enabled: enabled)
            } catch let error as GemServiceError {
                isPresentingToastMessage = .error(error.localizedDescription)
            } catch {
                debugLog("SelectAssetSceneViewModel set asset enabled error: \(error)")
            }
        case .navigate, .select:
            break
        }
    }

    func updateRequest() {
        assetsQuery.request.searchBy = searchableQuery
        state = isNetworkSearchEnabled ? .loading : .noData
    }
}

// MARK: - Actions

extension SelectAssetSceneViewModel {
    func onAssetAction(action: ListAssetItemAction, assetData: AssetData) {
        let asset = assetData.asset
        switch action {
        case let .switcher(enabled):
            Task {
                await setAssetEnabled(assetId: asset.id, enabled: enabled)
            }
        case .copy:
            let address = assetData.account.address
            copyToast = addressCopy(chain: asset.chain.toGem(), address: address)
            Task {
                await setAssetEnabled(assetId: asset.id, enabled: true)
            }
        }
    }

    func onSelectAsset(_ assetData: AssetData) {
        recordSelection(asset: assetData.asset)
        select(assetData)
    }

    func displayAssetData(_ assetData: AssetData) -> AssetData {
        guard let displayAsset = flow.displayAsset else { return assetData }
        return AssetData(
            asset: displayAsset.toPrimitives(),
            balance: assetData.balance,
            account: assetData.account,
            price: assetData.price,
            priceAlerts: assetData.priceAlerts,
            metadata: assetData.metadata,
            associations: assetData.associations,
        )
    }

    public func onSelectRecent(_ asset: Asset) {
        switch flow.rowAction {
        case .navigate:
            if let assetData = assetData(for: asset) {
                select(assetData)
            }
        case .select:
            onSelectAssetAction?(asset)
        case .toggle:
            break
        }
        recentModel.dismiss()
    }

    func onSelectAddCustomToken() {
        isPresentingAddToken.toggle()
    }

    public func onOpenFilter() {
        filterDraft = filterSession
    }

    func onSelectChains(_ chains: [Chain]) {
        filterDraft = filterDraft.onChains(chains: chains.map(\.rawValue))
    }

    func onClearFilter() {
        filterDraft = filterDraft.onClear()
    }

    func onConfirmFilter() {
        updateFilter(filterDraft)
    }
}

// MARK: - Private

extension SelectAssetSceneViewModel {
    private func updateFilter(_ session: GemAssetsFilterSession) {
        filterSession = session
        filterView = session.viewState()
        let filters = filterView.filters.map { $0.map() }
        assetsQuery.request.filters = filters
        recentModel.query.request.filters = filters
    }

    private func recordSelection(asset: Asset) {
        if let action = flow.action {
            recentModel.add(action: action, asset: asset)
        }
    }

    private func select(_ assetData: AssetData) {
        if let recipient {
            Task {
                await selectPayment(recipient, assetData: assetData)
            }
        } else {
            route = .asset(SelectAssetInput(type: selectType, assetData: assetData))
        }
    }

    private func selectPayment(_ payment: GemPaymentRecipient, assetData: AssetData) async {
        do {
            switch try await paymentService.prepareAsset(payment: payment, assetId: assetData.asset.id) {
            case let .confirm(transfer): route = .transfer(.confirm(transfer))
            case let .amount(payment): route = .transfer(.amount(AmountInput(request: .transfer(transfer: .send(payment: payment)), asset: assetData.asset)))
            case let .recipient(payment): route = .asset(SelectAssetInput(type: selectType, assetData: assetData, recipient: payment))
            }
        } catch {
            debugLog("SelectAssetScene payment step error: \(error)")
        }
    }

    private func assetData(for asset: Asset) -> AssetData? {
        if let assetData = assets.first(where: { $0.asset.id == asset.id }) {
            return assetData
        }
        guard let account = try? wallet.account(for: asset.chain) else {
            return nil
        }
        return .with(asset: asset, account: account)
    }

    private func searchAssets(query: String) async {
        do {
            let assets = try await service.searchAssets(query: query).map { $0.toPrimitives() }
            guard flow.searchStep(query: searchableQuery) == .search(query: query) else { return }
            state = .data(assets)
        } catch {
            guard flow.searchStep(query: searchableQuery) == .search(query: query) else { return }
            showError(error)
        }
    }

    private func showError(_ error: any Error) {
        state.setError(error)
        debugLog("SelectAssetScene scene error: \(error)")
    }
}
