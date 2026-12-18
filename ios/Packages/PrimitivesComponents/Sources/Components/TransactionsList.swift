// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemTransactionRow
import GemstonePrimitives
import Primitives
import SwiftUI

public struct TransactionsList<Content: View>: View {
    private let sections: [ListSection<GemTransactionRow>]
    private let onEndReached: () -> Void
    private let content: (GemTransactionRow) -> Content

    public init(
        sections: [ListSection<GemTransactionRow>],
        onEndReached: @escaping () -> Void = {},
        @ViewBuilder content: @escaping (GemTransactionRow) -> Content,
    ) {
        self.sections = sections
        self.onEndReached = onEndReached
        self.content = content
    }

    public var body: some View {
        let endRowIds = sections.lastRowIds(GemConstants.listPrefetchRows)
        ForEach(sections) { section in
            Section {
                ForEach(section.values) { row in
                    content(row)
                        .accessibilityIdentifier("transaction")
                        .onAppear {
                            if endRowIds.contains(row.id) {
                                onEndReached()
                            }
                        }
                }
            } header: {
                section.title.map { Text($0) }
            }
        }
    }
}

public extension TransactionsList where Content == NavigationLink<TransactionView, Never> {
    init(
        sections: [ListSection<GemTransactionRow>],
        onEndReached: @escaping () -> Void = {},
    ) {
        self.init(sections: sections, onEndReached: onEndReached) { row in
            NavigationLink(value: Scenes.Transaction(id: row.id)) {
                TransactionView(row: row)
            }
        }
    }
}
