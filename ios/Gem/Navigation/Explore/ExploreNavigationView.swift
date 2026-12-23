// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import Primitives
import PrimitivesComponents
import SwiftUI

struct ExploreNavigationView: View {
    @Environment(\.navigationState) private var navigationState

    private let model: ExploreSceneViewModel
    private let wallet: Wallet

    init(model: ExploreSceneViewModel, wallet: Wallet) {
        self.model = model
        self.wallet = wallet
    }

    var body: some View {
        SearchNavigationView(tab: .explore, wallet: wallet) {
            ExploreScene(model: model, wallet: wallet)
        }
        .toolbar {
            if !navigationState.isSearching(in: .explore) {
                ToolbarSearchItem { navigationState.setSearching(true, in: .explore) }
            }
        }
    }
}
