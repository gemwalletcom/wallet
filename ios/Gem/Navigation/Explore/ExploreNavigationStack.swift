// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Explore
import Primitives
import SwiftUI
import Wallet

struct ExploreNavigationStack: View {
    @Environment(\.navigationRouter) private var navigationRouter
    @Environment(\.navigationState) private var navigationState
    @Environment(\.viewModelFactory) private var viewModelFactory

    let wallet: Wallet

    var body: some View {
        NavigationStack(path: navigationState.explore.binding) {
            ExploreScene(
                model: viewModelFactory.exploreScene(
                    onSelectSearch: navigationState.openWalletSearch,
                    onSelectAsset: navigationRouter.openAsset,
                ),
                wallet: wallet,
            )
            .navigationDestination(keyedBy: Scenes.AssetsResults.self, in: wallet.id) { destination in
                AssetsResultsScene(
                    model: viewModelFactory.assetsResultsScene(
                        wallet: wallet,
                        destination: destination,
                        onSelectAsset: navigationRouter.openAsset,
                    ),
                )
            }
        }
    }
}
