// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import protocol Gemstone.GemExploreServiceProtocol
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import Primitives

public extension MarketChartSceneViewModel {
    @MainActor
    static func mock(
        service: any GemExploreServiceProtocol = GemExploreServiceMock(),
        preferences: ObservablePreferences = .mock(),
        metric: MarketMetric = .marketCap,
    ) -> MarketChartSceneViewModel {
        MarketChartSceneViewModel(service: service, preferences: preferences, metric: metric)
    }
}
