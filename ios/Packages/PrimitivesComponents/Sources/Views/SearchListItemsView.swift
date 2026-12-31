// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemSearchListRow
import SwiftUI

public struct SearchListItemsView: View {
    private let rows: [GemSearchListRow]

    public init(rows: [GemSearchListRow]) {
        self.rows = rows
    }

    public var body: some View {
        ForEach(rows, id: \.list.id) { row in
            NavigationLink(value: row.destination) {
                ListItemView(model: row.listItem)
            }
            .accessibilityIdentifier(row.list.id)
        }
    }
}
