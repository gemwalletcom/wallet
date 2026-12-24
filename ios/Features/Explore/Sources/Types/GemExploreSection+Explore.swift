// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.GemExploreList
import enum Gemstone.GemExploreSection

extension GemExploreSection {
    enum SectionId: Hashable {
        case markets
        case assets(GemExploreList)
        case lists
    }

    var sectionId: SectionId {
        switch self {
        case .markets: .markets
        case let .assets(list, _, _, _): .assets(list)
        case .lists: .lists
        }
    }
}
