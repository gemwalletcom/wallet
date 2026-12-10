// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import Primitives

public extension ViewModelFactory {
    @MainActor
    func exploreScene(
        onSelectSearch: VoidAction,
        onSelectAsset: AssetAction,
    ) -> ExploreSceneViewModel {
        ExploreSceneViewModel(
            service: exploreService,
            preferences: observablePreferences,
            onSelectSearch: onSelectSearch,
            onSelectAsset: onSelectAsset,
        )
    }
}
