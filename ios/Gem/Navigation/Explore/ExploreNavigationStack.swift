// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import Primitives
import SwiftUI

struct ExploreNavigationStack: View {
    @Environment(\.navigationRouter) private var navigationRouter
    @Environment(\.viewModelFactory) private var viewModelFactory

    let wallet: Wallet

    var body: some View {
        TabNavigationStack(tab: .explore, wallet: wallet) {
            ExploreNavigationView(
                model: viewModelFactory.exploreScene(onSelectAsset: navigationRouter.openAsset),
                wallet: wallet,
            )
            .navigationDestination(for: Scenes.MarketChart.self) {
                MarketChartScene(model: viewModelFactory.marketChartScene(metric: $0.metric))
            }
        }
    }
}
