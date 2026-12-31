// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import protocol Gemstone.GemExploreServiceProtocol
import enum Gemstone.MarketMetric
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit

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
