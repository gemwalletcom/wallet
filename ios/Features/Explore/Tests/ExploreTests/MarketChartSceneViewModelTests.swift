// Copyright (c). Gem Wallet. All rights reserved.

@testable import Explore
import ExploreTestKit
import GemstonePrimitivesTestKit
import Primitives
import Testing

@MainActor
struct MarketChartSceneViewModelTests {
    @Test
    func loadShowsTheMetricChart() async {
        let model = MarketChartSceneViewModel.mock()
        #expect(model.chartPhase == .loading)

        await model.load()

        #expect(model.chartPhase == .data(data: .mock()))
    }

    @Test
    func selectingAPeriodKeepsTheMetricPeriods() {
        let model = MarketChartSceneViewModel.mock(metric: .fearGreed)

        model.selectedPeriod = .year

        #expect(model.selectedPeriod == .year)
        #expect(model.periods == [.week, .month, .year])
    }
}
