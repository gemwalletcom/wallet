// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import struct Gemstone.GemListWindow
import struct Gemstone.GemTransactionRow
import GemstonePrimitives
import Localization
import Primitives
import PrimitivesComponents
import Store

@Observable
@MainActor
final class SupportTransactionsSceneViewModel {
    let query: ObservableQuery<TransactionsQuery>

    private var window: GemListWindow = .transactions
    private let onSelect: (TransactionListItem) -> Void

    init(walletId: WalletId, onSelect: @escaping (TransactionListItem) -> Void) {
        self.onSelect = onSelect
        query = ObservableQuery(TransactionsQuery(walletId: walletId, type: .all, limit: GemListWindow.transactions.limit), initialValue: [])
    }

    var title: String { Localized.Activity.title }
    var sections: [ListSection<GemTransactionRow>] { transactionListSections(query.value) }

    func onSelect(_ row: GemTransactionRow) {
        guard let item = query.value.first(where: { $0.transaction.id == row.id }) else { return }
        onSelect(item)
    }

    func onEndReached() {
        window = window.onEndReached(rowCount: sections.rowCount())
        query.setLimit(window.limit)
    }
}
