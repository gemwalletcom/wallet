// Copyright (c). Gem Wallet. All rights reserved.

import Components
import func Gemstone.chainRow
import Localization
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

public struct AssetsFilterScene: View {
    @Environment(\.dismiss) var dismiss
    @Bindable var model: SelectAssetSceneViewModel

    @State private var isPresentingChains: Bool = false

    public init(model: SelectAssetSceneViewModel) {
        self.model = model
    }

    public var body: some View {
        let state = model.filterDraftView
        List {
            SelectFilterView(
                typeModel: ChainsFilterTypeViewModel(summary: state.chainsSummary),
                action: onSelectChainsFilter,
            )

            if state.showsBalanceToggle {
                ListItemToggleView(
                    isOn: $model.hasBalance,
                    title: Localized.Filter.hasBalance,
                    imageStyle: .settings(assetImage: .image(Images.Filters.balance)),
                )
            }
        }
        .contentMargins(.top, .scene.top, for: .scrollContent)
        .listStyle(.insetGrouped)
        .navigationTitle(Localized.Filter.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarDismissItem()
            if state.isFiltered {
                ToolbarClearItem(title: Localized.Filter.clear, action: model.onClearFilter)
            }
            ToolbarConfirmItem(action: onConfirm)
        }
        .navigationDestination(isPresented: $isPresentingChains) {
            SelectableListFilterView(
                model: model.networksModel,
                clearTitle: Localized.Filter.clear,
                onChange: model.onSelectChains,
                listContent: { ChainView(model: chainRow(chain: $0.rawValue)) },
            )
        }
    }
}

// MARK: - Actions

extension AssetsFilterScene {
    private func onConfirm() {
        model.onConfirmFilter()
        dismiss()
    }

    private func onSelectChainsFilter() {
        isPresentingChains = true
    }
}
