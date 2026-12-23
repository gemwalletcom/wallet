// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import enum Gemstone.GemChartPhase
import struct Gemstone.GemChartSession
import protocol Gemstone.GemExploreServiceProtocol
import enum Gemstone.MarketMetric
import GemstonePrimitives
import GemstoneServices
import Primitives
import PrimitivesComponents

@Observable
@MainActor
public final class MarketChartSceneViewModel: ChartListViewable {
    private let service: any GemExploreServiceProtocol
    private let preferences: ObservablePreferences
    private let metric: Gemstone.MarketMetric

    private var session: GemChartSession {
        didSet { chartPhase = service.chartPhase(session: session) }
    }

    public private(set) var chartPhase: GemChartPhase

    public init(
        service: any GemExploreServiceProtocol,
        preferences: ObservablePreferences,
        metric: Primitives.MarketMetric,
    ) {
        self.service = service
        self.preferences = preferences
        self.metric = metric.toGem()
        let session = service.newChartSession(metric: metric.toGem())
        self.session = session
        chartPhase = service.chartPhase(session: session)
    }

    var title: String {
        metric.title
    }

    var currency: Primitives.Currency {
        preferences.currency
    }

    public var selectedPeriod: ChartPeriod {
        get { session.period.toPrimitives() }
        set { session = session.onSelectPeriod(period: newValue.toGem()) }
    }

    public var periods: [ChartPeriod] {
        session.periods().map { $0.toPrimitives() }
    }
}

// MARK: - Actions

public extension MarketChartSceneViewModel {
    func load() async {
        session = session.onRefresh()
        let result = await service.loadChart(metric: metric, period: session.period, currency: session.currency)
        session = session.onResult(result: result)
    }

    internal func onChangeCurrency() async {
        let next = session.onCurrency(currency: currency.toGem())
        guard next != session else { return }
        session = next
        await load()
    }

    func onZoom(_ magnification: Double, anchor: Double) {
        let zoomed = session.onZoom(magnification: magnification, anchor: anchor)
        guard zoomed.zoom != session.zoom else { return }
        session = zoomed
    }

    func onPan(_ fraction: Double) {
        let panned = session.onPan(fraction: fraction)
        guard panned.zoom != session.zoom else { return }
        session = panned
    }
}
