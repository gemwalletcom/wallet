// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import struct Gemstone.GemListWindow
import enum Gemstone.GemTransactionFilter
import struct Gemstone.GemTransactionRow
import struct Gemstone.GemTransactionsFilterSession
import struct Gemstone.GemTransactionsFilterView
import func Gemstone.newTransactionsFilterSession
import GemstonePrimitives
import Localization
import Primitives
import PrimitivesComponents
import Store

@Observable
@MainActor
public final class TransactionsFilterSceneViewModel {
    private var session: GemTransactionsFilterSession
    private var draft: GemTransactionsFilterSession
    private var window: GemListWindow = .transactions
    public private(set) var viewState: GemTransactionsFilterView

    public let query: ObservableQuery<MappedQuery<TransactionsQuery, [ListSection<GemTransactionRow>]>>

    var isPresentingPage: TransactionsFilterPage?

    public init(wallet: Wallet, chains: [Chain], type: TransactionsQueryType) {
        let session = newTransactionsFilterSession(chains: chains.map(\.rawValue), walletType: wallet.type.toGem())
        let viewState = session.viewState()
        self.session = session
        draft = session
        self.viewState = viewState

        let request = TransactionsQuery(
            walletId: wallet.id,
            type: type,
            filter: viewState.filter.toPrimitives(),
            limit: GemListWindow.transactions.limit,
        )
        query = ObservableQuery(MappedQuery(request, transform: transactionListSections), initialValue: [])
    }

    func onOpen() {
        draft = session
        isPresentingPage = nil
    }

    func onSelectChains(_ chains: [Chain]) {
        draft = draft.onChains(chains: chains.map(\.rawValue))
    }

    func onSelectTypes(_ types: [GemTransactionFilter]) {
        draft = draft.onTypes(types: types)
    }

    func onClearDraft() {
        draft = draft.onClear()
    }

    func onConfirm() {
        update(draft)
    }

    public func onClear() {
        update(session.onClear())
    }

    public func onEndReached() {
        window = window.onEndReached(rowCount: query.value.rowCount())
        query.setLimit(window.limit)
    }

    public var isAnyFilterSpecified: Bool {
        viewState.isFiltered
    }

    var draftState: GemTransactionsFilterView {
        draft.viewState()
    }

    var title: String {
        Localized.Filter.title
    }

    var clear: String {
        Localized.Filter.clear
    }

    var networksModel: SelectableListViewModel<Chain> {
        SelectableListViewModel(
            networks: .data(.plain(draft.chains.map { Chain(core: $0) })),
            selectedItems: draft.selectedChains.map { Chain(core: $0) },
            selectionType: .multiSelection,
        )
    }

    var typesModel: SelectableListViewModel<GemTransactionFilter> {
        SelectableListViewModel(
            title: Localized.Filter.types,
            state: .data(.plain(viewState.types)),
            selectedItems: draft.selectedTypes,
            selectionType: .multiSelection,
        )
    }
}

// MARK: - Actions

extension TransactionsFilterSceneViewModel {
    func onSelectChainsFilter() {
        isPresentingPage = .chains
    }

    func onSelectTypesFilter() {
        isPresentingPage = .types
    }
}

// MARK: - Private

extension TransactionsFilterSceneViewModel {
    private func update(_ session: GemTransactionsFilterSession) {
        guard session != self.session else { return }
        self.session = session
        viewState = session.viewState()
        window = .transactions
        query.request.base = query.request.base.with(filter: viewState.filter.toPrimitives()).with(limit: window.limit)
    }
}
