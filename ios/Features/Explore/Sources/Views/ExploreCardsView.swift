// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

struct ExploreCardsView<Item, ID: Hashable, Card: View>: View {
    private static var visibleCards: Int {
        3
    }

    private let items: [Item]
    private let id: KeyPath<Item, ID>
    private let card: (Item) -> Card

    init(items: [Item], id: KeyPath<Item, ID>, @ViewBuilder card: @escaping (Item) -> Card) {
        self.items = items
        self.id = id
        self.card = card
    }

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: .small) {
                ForEach(items, id: id) { item in
                    card(item)
                        .containerRelativeFrame(.horizontal, count: Self.visibleCards, spacing: .small)
                }
            }
            .fixedSize(horizontal: false, vertical: true)
        }
        .scrollIndicators(.hidden)
        .scrollBounceBehavior(.basedOnSize, axes: .horizontal)
        .scrollClipDisabled()
    }
}
