// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import Primitives
import SwiftUI

struct ExploreNavigationView: View {
    @Environment(\.viewModelFactory) private var viewModelFactory

    @State private var model: ExploreSceneViewModel
    private let wallet: Wallet

    init(model: ExploreSceneViewModel, wallet: Wallet) {
        _model = State(initialValue: model)
        self.wallet = wallet
    }

    var body: some View {
        ExploreScene(model: model, wallet: wallet)
            .sheet(item: $model.isPresentingSheet) { sheet in
                switch sheet {
                case let .marketChart(metric):
                    MarketChartScene(model: viewModelFactory.marketChartScene(metric: metric))
                }
            }
    }
}
