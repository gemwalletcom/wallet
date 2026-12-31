// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.MarketMetric

public enum ExploreSheetType: Identifiable {
    case marketChart(MarketMetric)

    public var id: String {
        switch self {
        case let .marketChart(metric): "marketChart-\(metric)"
        }
    }
}
