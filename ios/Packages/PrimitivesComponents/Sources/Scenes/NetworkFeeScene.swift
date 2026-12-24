// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemNetworkFeeChange
import Localization
import Primitives
import Style
import SwiftUI

struct NetworkFeeScene: View {
    @Environment(\.dismiss) private var dismiss

    private let model: NetworkFeeSceneViewModel

    @State private var change = GemNetworkFeeChange()
    @State private var isPresentingCustomFee = false
    @State private var isPresentingFeeAssetSelection = false

    init(model: NetworkFeeSceneViewModel) {
        self.model = model
    }

    var body: some View {
        let model = model.with(change: change)
        List {
            if model.showFeeAssets, let selectedFeeAsset = model.selectedFeeAssetItem {
                Section {
                    NavigationCustomLink(
                        with: ListItemView(model: selectedFeeAsset.listItem),
                        action: { isPresentingFeeAssetSelection = true },
                    )
                } header: {
                    Text(Localized.Swap.youPay)
                        .listRowInsets(.horizontalMediumInsets)
                }
            }

            if model.showFeeRates {
                Section {
                    ForEach(model.feeRateRows, id: \.title) { row in
                        let feeRow = FeeRow(
                            emoji: row.emoji,
                            isSelected: row.isSelected,
                            model: model.rowItem(for: row),
                        )
                        switch row.kind {
                        case let .priority(priority):
                            Button(action: { change.selection = .priority(priority: priority) }, label: { feeRow })
                        case .custom:
                            NavigationCustomLink(with: feeRow) { isPresentingCustomFee = true }
                        }
                    }
                } footer: {
                    Text(model.infoIcon)
                        .textStyle(.caption)
                        .multilineTextAlignment(.leading)
                        .headerProminence(.increased)
                }
            }

            if change.feeAssetId == nil || model.value != nil {
                Section {
                    ForEach(model.feeItems, id: \.title) {
                        ListItemView(model: $0)
                    }
                    ListItemView(model: model.feeListItem)
                }
            }
        }
        .contentMargins(.top, .scene.top, for: .scrollContent)
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarDismissItem()
            if model.showConfirm {
                ToolbarConfirmItem {
                    model.confirm(change)
                    dismiss()
                }
            }
        }
        .navigationDestination(isPresented: $isPresentingCustomFee) {
            if let customFeeModel = model.customFeeModel() {
                NetworkFeeCustomScene(
                    model: customFeeModel,
                    onConfirm: { dismiss() },
                )
            }
        }
        .navigationDestination(isPresented: $isPresentingFeeAssetSelection) {
            SelectableListView(
                model: .constant(model.feeAssetsViewModel),
                onFinishSelection: {
                    change.feeAssetId = $0.first?.id
                    isPresentingFeeAssetSelection = false
                },
                listContent: { ListItemView(model: $0.listItem) },
            )
            .navigationTitle(model.feeAssetsViewModel.title)
        }
    }
}

private struct FeeRow: View {
    let emoji: String
    let isSelected: Bool
    let model: ListItemModel

    var body: some View {
        HStack(spacing: .space12) {
            EmojiView(color: Colors.grayBackground, emoji: emoji)
                .frame(width: Sizing.image.asset, height: Sizing.image.asset)
                .assetBadge(isSelected ? Images.Wallets.selected : nil)

            ListItemView(model: model)
        }
    }
}
