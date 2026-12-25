// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemListWindow
import GemstonePrimitives
import Primitives
import PrimitivesComponents
import PrimitivesTestKit
@testable import Store
import Testing
@testable import Transactions
import TransactionsTestKit

@MainActor
struct TransactionsFilterSceneViewModelTests {
    @Test
    func aChainSelectionReachesTheRequestOnConfirm() {
        let model = TransactionsFilterSceneViewModel.mock()

        model.onSelectChains([.bitcoin])

        #expect(model.networksModel.selectedItems == [.bitcoin])
        #expect(model.draftState.isFiltered)
        #expect(model.isAnyFilterSpecified == false)

        model.onConfirm()

        #expect(model.query.request.base.filter?.chains == [.bitcoin])
        #expect(model.isAnyFilterSpecified)
    }

    @Test
    func openingAgainDropsAnUnsavedSelection() {
        let model = TransactionsFilterSceneViewModel.mock()

        model.onSelectChains([.bitcoin])
        model.onOpen()
        model.onConfirm()

        #expect(model.networksModel.selectedItems.isEmpty)
        #expect(model.isAnyFilterSpecified == false)
    }

    @Test
    func aFilterChangeStartsFromTheFirstPage() {
        let model = TransactionsFilterSceneViewModel.mock()
        let firstPage = { model.query.request.base.with(limit: GemListWindow.transactions.limit) }
        model.query.value = transactionListSections(Array(repeating: .mock(), count: GemListWindow.transactions.limit))
        model.onEndReached()
        #expect(model.query.request.base != firstPage())

        model.onSelectChains([.bitcoin])
        model.onConfirm()

        #expect(model.query.request.base == firstPage())
        #expect(model.query.request.base.filter?.chains == [.bitcoin])
    }

    @Test
    func aTypeSelectionMapsToItsTransactionTypes() {
        let model = TransactionsFilterSceneViewModel.mock()
        let unfiltered = model.query.request.base.filter?.transactionTypes

        model.onSelectTypes([.transfers])
        model.onConfirm()

        #expect(model.typesModel.selectedItems == [.transfers])
        #expect(model.query.request.base.filter?.transactionTypes == [.transfer, .transferNFT])
        #expect(model.isAnyFilterSpecified)

        model.onClearDraft()
        #expect(model.isAnyFilterSpecified)

        model.onConfirm()
        #expect(model.query.request.base.filter?.transactionTypes == unfiltered)
        #expect(model.isAnyFilterSpecified == false)
    }

    @Test
    func eachFilterOpensOnItsOwnPage() {
        let model = TransactionsFilterSceneViewModel.mock()

        model.onSelectChainsFilter()
        #expect(model.isPresentingPage == .chains)

        model.onSelectTypesFilter()
        #expect(model.isPresentingPage == .types)
    }
}
