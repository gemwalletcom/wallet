// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemExplore
import protocol Gemstone.GemExploreServiceProtocol
import struct Gemstone.Wallet

public final class GemExploreServiceMock: GemExploreServiceProtocol {
    private let refreshed: @Sendable (GemExplore) -> GemExplore

    public init(refreshed: @escaping @Sendable (GemExplore) -> GemExplore = { GemExplore(state: .data, sections: $0.sections) }) {
        self.refreshed = refreshed
    }

    public func refresh(wallet _: Wallet, explore: GemExplore) async -> GemExplore {
        refreshed(explore)
    }
}
