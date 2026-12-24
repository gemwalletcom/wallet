// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemSearchListRow
import GemstonePrimitives
import Primitives
import PrimitivesComponents
import Testing

struct GemSearchListRowTests {
    @Test
    func aListRowOpensItsResults() {
        let row = GemSearchListRow(list: AssetList(id: "stocks", name: "Stocks", count: 2).toGem(), subtitle: "2", imageUrl: "")

        #expect(row.destination == Scenes.AssetsResults(searchQuery: "", scope: .list("stocks"), title: "Stocks"))
    }
}
