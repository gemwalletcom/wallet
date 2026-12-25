// Copyright (c). Gem Wallet. All rights reserved.

import Assets
import Components
import Foundation
import PrimitivesComponents
import SwiftUI

struct AddAssetPriceAlertsNavigationStack: View {
    @State private var selectAssetModel: SelectAssetSceneViewModel

    init(selectAssetModel: SelectAssetSceneViewModel) {
        self.selectAssetModel = selectAssetModel
    }

    var body: some View {
        NavigationStack {
            SelectAssetScene(
                model: selectAssetModel,
            )
            .toolbarDismissItem()
            .navigationBarTitleDisplayMode(.inline)
        }
    }
}
