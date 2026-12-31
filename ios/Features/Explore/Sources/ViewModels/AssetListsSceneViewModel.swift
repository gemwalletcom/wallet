// Copyright (c). Gem Wallet. All rights reserved.

import func Gemstone.searchListRows
import struct Gemstone.GemSearchListRow
import GemstonePrimitives
import Localization
import Primitives

public struct AssetListsSceneViewModel {
    private let destination: Scenes.AssetLists

    public init(destination: Scenes.AssetLists) {
        self.destination = destination
    }

    var title: String {
        Localized.Common.lists
    }

    var rows: [GemSearchListRow] {
        searchListRows(lists: destination.lists.map { $0.toGem() })
    }
}
