// Copyright (c). Gem Wallet. All rights reserved.

import Components
import func Gemstone.chainRow
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

public struct TransactionsFilterScene: View {
    @Environment(\.dismiss) private var dismiss
    @Binding private var model: TransactionsFilterSceneViewModel

    public init(model: Binding<TransactionsFilterSceneViewModel>) {
        _model = model
    }

    public var body: some View {
        let state = model.draftState
        List {
            SelectFilterView(
                typeModel: ChainsFilterTypeViewModel(summary: state.chainsSummary),
                action: model.onSelectChainsFilter,
            )
            .accessibilityIdentifier("filter_networks")
            SelectFilterView(
                typeModel: TransactionsFilterTypeViewModel(summary: state.typesSummary),
                action: model.onSelectTypesFilter,
            )
        }
        .contentMargins(.top, .scene.top, for: .scrollContent)
        .listStyle(.insetGrouped)
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarDismissItem()
            if state.isFiltered {
                ToolbarClearItem(title: model.clear, action: model.onClearDraft)
            }
            ToolbarConfirmItem(action: onConfirm)
        }
        .navigationDestination(item: $model.isPresentingPage) { page in
            switch page {
            case .chains:
                SelectableListFilterView(
                    model: model.networksModel,
                    clearTitle: model.clear,
                    onChange: model.onSelectChains,
                    listContent: { ChainView(model: chainRow(chain: $0.rawValue)).accessibilityIdentifier($0.rawValue) },
                )
            case .types:
                SelectableListFilterView(
                    model: model.typesModel,
                    clearTitle: model.clear,
                    onChange: model.onSelectTypes,
                    listContent: { ListItemView(model: $0.listItem) },
                )
            }
        }
    }
}

// MARK: - Actions

extension TransactionsFilterScene {
    private func onConfirm() {
        model.onConfirm()
        dismiss()
    }
}
