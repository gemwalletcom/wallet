// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import struct Gemstone.GemExplore
import struct Gemstone.GemExploreAssetItem
import enum Gemstone.GemExploreList
import enum Gemstone.GemExploreSection
import protocol Gemstone.GemExploreServiceProtocol
import enum Gemstone.GemSearchScope
import GemstonePrimitives
import GemstoneServices
import Localization
import Primitives
import PrimitivesComponents

@Observable
@MainActor
public final class ExploreSceneViewModel {
    private let service: any GemExploreServiceProtocol
    private let preferences: ObservablePreferences
    private let onSelectSearchAction: VoidAction
    private let onSelectAssetAction: AssetAction

    private var explore = GemExplore(state: .loading, sections: [])

    public init(
        service: any GemExploreServiceProtocol,
        preferences: ObservablePreferences,
        onSelectSearch: VoidAction,
        onSelectAsset: AssetAction,
    ) {
        self.service = service
        self.preferences = preferences
        onSelectSearchAction = onSelectSearch
        onSelectAssetAction = onSelectAsset
    }

    var title: String {
        Localized.Explore.title
    }

    var searchPlaceholder: String {
        Localized.Explore.searchPlaceholder
    }

    var currency: Currency {
        preferences.currency
    }

    var state: StateViewType<[GemExploreSection]> {
        explore.state.stateViewType(explore.sections.isEmpty ? nil : explore.sections)
    }

    func listDestination(list: GemExploreList, scope: GemSearchScope) -> Scenes.AssetsResults {
        Scenes.AssetsResults(
            searchQuery: .empty,
            scope: WalletSearchTag(scope),
            title: list.title,
        )
    }
}

// MARK: - Actions

extension ExploreSceneViewModel {
    func refresh(wallet: Wallet) async {
        explore = await service.refresh(wallet: wallet.toGem(), explore: explore)
    }

    func onSelectSearch() {
        onSelectSearchAction?()
    }

    func onSelectAsset(_ item: GemExploreAssetItem) {
        onSelectAssetAction?(item.asset.toPrimitives())
    }
}
