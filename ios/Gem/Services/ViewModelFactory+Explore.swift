// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import enum Gemstone.MarketMetric
import Primitives

public extension ViewModelFactory {
    @MainActor
    func exploreScene(onSelectAsset: AssetAction) -> ExploreSceneViewModel {
        ExploreSceneViewModel(
            service: exploreService,
            preferences: observablePreferences,
            onSelectAsset: onSelectAsset,
        )
    }

    @MainActor
    func marketChartScene(metric: Gemstone.MarketMetric) -> MarketChartSceneViewModel {
        MarketChartSceneViewModel(
            service: exploreService,
            preferences: observablePreferences,
            metric: metric,
        )
    }
}
