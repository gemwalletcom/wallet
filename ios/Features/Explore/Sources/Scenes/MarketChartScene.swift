// Copyright (c). Gem Wallet. All rights reserved.

import PrimitivesComponents
import SwiftUI

public struct MarketChartScene: View {
    @State private var model: MarketChartSceneViewModel

    public init(model: MarketChartSceneViewModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        ChartListView(model: model) {
            EmptyView()
        }
        .task(id: model.currency) {
            await model.onChangeCurrency()
        }
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
    }
}
