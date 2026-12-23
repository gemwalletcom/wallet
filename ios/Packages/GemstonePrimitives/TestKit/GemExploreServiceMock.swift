// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.ChartPeriod
import enum Gemstone.Currency
import enum Gemstone.GemChartPhase
import struct Gemstone.GemChartResult
import struct Gemstone.GemChartSession
import struct Gemstone.GemChartZoom
import struct Gemstone.GemExplore
import protocol Gemstone.GemExploreServiceProtocol
import enum Gemstone.MarketMetric
import struct Gemstone.Wallet

public final class GemExploreServiceMock: GemExploreServiceProtocol {
    private let refreshed: @Sendable (GemExplore) -> GemExplore

    public init(refreshed: @escaping @Sendable (GemExplore) -> GemExplore = { GemExplore(state: .data, sections: $0.sections) }) {
        self.refreshed = refreshed
    }

    public func refresh(wallet _: Wallet, explore: GemExplore) async -> GemExplore {
        refreshed(explore)
    }

    public func newChartSession(metric: MarketMetric) -> GemChartSession {
        GemChartSession(
            metric: metric,
            period: .month,
            currency: .usd,
            rate: .pending,
            chart: nil,
            error: nil,
            isLoading: true,
            isRefreshing: false,
            zoom: GemChartZoom(scale: 1, offset: 0),
            style: .line,
            hasCandles: false,
            candles: [],
            candlesError: nil,
            needsCandles: false,
        )
    }

    public func chartPhase(session: GemChartSession) -> GemChartPhase {
        session.isLoading ? .loading : session.chart.map { _ in .data(data: .mock()) } ?? .noData
    }

    public func loadChart(metric _: MarketMetric, period: ChartPeriod, currency: Currency) async -> GemChartResult {
        GemChartResult(request: .chart(period: period, currency: currency), rate: nil, state: .data, chart: .mock(), candles: [])
    }
}
