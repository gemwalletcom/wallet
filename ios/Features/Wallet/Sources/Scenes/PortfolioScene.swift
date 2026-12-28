// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

public struct PortfolioScene: View {
    @State private var model: PortfolioSceneViewModel

    public init(model: PortfolioSceneViewModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        NavigationStack {
            ChartListView(model: model) {
                if model.statisticRows.isNotEmpty {
                    Section {
                        ForEach(Array(model.statisticRows.enumerated()), id: \.offset) { _, row in
                            GemListRowView(row: row)
                        }
                    } header: {
                        Text(model.statisticsTitle)
                    }
                }
                if model.assets.isNotEmpty {
                    Section {
                        ForEach(model.assets, id: \.assetId) { asset in
                            Button(action: { model.onSelectAsset(asset) }) {
                                ListAssetItemView(row: asset.row, isSelected: asset.isSelected)
                            }
                            .tint(Colors.black)
                        }
                    } header: {
                        Text(model.assetsTitle)
                    }
                }
            }
            .task(id: model.selectedType) { await model.loadIfNeeded() }
            .task(id: model.selectedAsset?.assetId) { await model.loadIfNeeded() }
            .navigationTitle(model.navigationTitle)
            .navigationBarTitleDisplayMode(.inline)
            .toolbarDismissItem()
            .toolbar {
                if model.showSegmentedControl {
                    ToolbarItem(placement: .principal) {
                        Picker("", selection: $model.selectedType) {
                            ForEach(PortfolioType.allCases) { type in
                                Text(type.title).tag(type)
                            }
                        }
                        .pickerStyle(.segmented)
                        .fixedSize()
                    }
                }
                ToolbarItem(placement: .topBarTrailing) {
                    Menu {
                        Picker("", selection: $model.selectedChartType) {
                            ForEach(PortfolioChartType.allCases) { type in
                                Text(type.title).tag(type)
                            }
                        }
                    } label: {
                        Text(model.selectedChartType.title)
                            .fontWeight(.semibold)
                    }
                }
            }
        }
    }
}
