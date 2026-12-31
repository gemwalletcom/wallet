// Copyright (c). Gem Wallet. All rights reserved.

import PrimitivesComponents
import Style
import SwiftUI

public struct AssetListsScene: View {
    private let model: AssetListsSceneViewModel

    public init(model: AssetListsSceneViewModel) {
        self.model = model
    }

    public var body: some View {
        List {
            Section {
                SearchListItemsView(rows: model.rows)
            }
            .listRowInsets(.assetListRowInsets)
        }
        .contentMargins([.top], .extraSmall, for: .scrollContent)
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
    }
}
