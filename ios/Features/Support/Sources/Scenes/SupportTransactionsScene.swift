// Copyright (c). Gem Wallet. All rights reserved.

import Components
import PrimitivesComponents
import Style
import SwiftUI

struct SupportTransactionsScene: View {
    @Environment(\.dismiss) private var dismiss

    let model: SupportTransactionsSceneViewModel

    var body: some View {
        List {
            TransactionsList(sections: model.sections, onEndReached: model.onEndReached) { row in
                NavigationCustomLink(with: TransactionView(row: row)) {
                    model.onSelect(row)
                    dismiss()
                }
            }
            .listRowInsets(.assetListRowInsets)
        }
        .listSectionSpacing(.compact)
        .scrollContentBackground(.hidden)
        .background { Colors.insetGroupedListStyle.ignoresSafeArea() }
        .bindQuery(model.query)
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
    }
}
