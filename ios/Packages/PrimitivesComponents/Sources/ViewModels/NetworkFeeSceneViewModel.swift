// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemFeeRateRow
import struct Gemstone.GemNetworkFeeChange
import struct Gemstone.GemNetworkFeeScreen
import GemstonePrimitives
import Localization
import Primitives
import Style
import SwiftUI

public struct NetworkFeeSceneViewModel {
    private let screen: GemNetworkFeeScreen?
    private let onConfirm: (@MainActor (GemNetworkFeeChange) -> Void)?

    public init(
        screen: GemNetworkFeeScreen?,
        onConfirm: (@MainActor (GemNetworkFeeChange) -> Void)? = nil,
    ) {
        self.screen = screen
        self.onConfirm = onConfirm
    }

    func with(change: GemNetworkFeeChange) -> NetworkFeeSceneViewModel {
        NetworkFeeSceneViewModel(screen: screen?.withChange(change: change), onConfirm: onConfirm)
    }

    // MARK: - Network Fee

    public var feeListItem: ListItemModel {
        ListItemModel(title: title, subtitle: value, subtitleExtra: fiatValue, placeholders: screen?.isLoading == true ? [.subtitle] : [])
    }

    public var title: String { Localized.Transfer.networkFee }
    public var infoIcon: String { Localized.FeeRates.info }
    var value: String? { screen?.fee?.amount.text() }
    var fiatValue: String? { screen?.fee?.fiat?.text() }
    public var showFeeRates: Bool { screen?.rates?.showsOptions ?? false }

    var feeItems: [ListItemModel] {
        (screen?.additionalFees ?? []).map { item in
            ListItemModel(title: item.option.title, subtitle: item.amount.amount.text(), subtitleExtra: item.amount.fiat?.text())
        }
    }

    var showFeeAssets: Bool {
        onConfirm != nil && screen?.feeAsset != nil
    }

    var showConfirm: Bool {
        onConfirm != nil && (showFeeRates || showFeeAssets)
    }

    var selectedFeeAssetItem: FeeAssetItem? {
        screen?.feeAsset?.feeAssetItem
    }

    var feeAssetsViewModel: SelectableListViewModel<FeeAssetItem> {
        SelectableListViewModel(
            title: Localized.Assets.selectAsset,
            state: .data(.plain((screen?.feeAssets ?? []).map { $0.feeAssetItem.selected($0.asset.id == screen?.feeAsset?.asset.id) })),
            selectionType: .badge,
        )
    }

    // MARK: - Fee Rates

    public var feeRateRows: [GemFeeRateRow] {
        screen?.rates?.rows ?? []
    }

    func rowItem(for row: GemFeeRateRow) -> ListItemModel {
        ListItemModel(
            title: row.title.text,
            subtitle: row.value?.text,
            subtitleStyle: .init(font: .callout, color: Colors.black, fontWeight: .medium),
            subtitleExtra: row.amount?.fiat?.text(),
            subtitleStyleExtra: .init(font: .footnote, color: Colors.gray),
        )
    }

    // MARK: - Custom Fee

    @MainActor
    func customFeeModel() -> NetworkFeeCustomViewModel? {
        screen?.custom.map { session in
            NetworkFeeCustomViewModel(session: session, onSelect: { confirm(GemNetworkFeeChange(selection: $0)) })
        }
    }

    @MainActor
    func confirm(_ change: GemNetworkFeeChange) {
        onConfirm?(change)
    }
}
