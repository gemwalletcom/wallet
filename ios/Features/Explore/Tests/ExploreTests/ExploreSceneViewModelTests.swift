// Copyright (c). Gem Wallet. All rights reserved.

@testable import Explore
import ExploreTestKit
import struct Gemstone.GemExplore
import struct Gemstone.GemExploreAssetItem
import enum Gemstone.GemExploreSection
import GemstonePrimitives
import GemstonePrimitivesTestKit
import Primitives
import PrimitivesTestKit
import Testing

@MainActor
struct ExploreSceneViewModelTests {
    private let trending = GemExploreSection.assets(
        list: .trending,
        layout: .cards,
        scope: .list(id: "trending"),
        items: [GemExploreAssetItem(asset: Asset.mock().toGem(), row: .mock(title: "BTC"))],
    )

    @Test
    func showsLoadingBeforeTheFirstAnswer() {
        #expect(ExploreSceneViewModel.mock().state.isLoading)
    }

    @Test
    func selectingAMarketPresentsItsChart() {
        let model = ExploreSceneViewModel.mock()

        model.onSelectMarket(.volume)

        #expect(model.isPresentingSheet?.id == ExploreSheetType.marketChart(.volume).id)
    }

    @Test
    func theListsTitleOpensEveryList() {
        let lists = [AssetList(id: "xstocks", name: "xStocks", count: 452), AssetList(id: "bstocks", name: "bStocks", count: 62)]

        let destination = ExploreSceneViewModel.mock().listsDestination(lists: lists.map { $0.toGem() })

        #expect(destination.lists == lists)
        #expect(AssetListsSceneViewModel(destination: destination).rows.map(\.subtitle) == ["452", "62"])
    }

    @Test
    func refreshHandsTheShownRecordBack() async {
        let section = trending
        let model = ExploreSceneViewModel.mock(
            service: GemExploreServiceMock { GemExplore(state: .data, sections: $0.sections + [section]) },
        )

        await model.refresh(wallet: .mock())
        await model.refresh(wallet: .mock())

        #expect(model.state.value == [trending, trending])
    }
}
