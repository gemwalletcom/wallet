// Copyright (c). Gem Wallet. All rights reserved.

import Explore
import protocol Gemstone.GemExploreServiceProtocol
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import Primitives
import PrimitivesTestKit

public extension ExploreSceneViewModel {
    @MainActor
    static func mock(
        service: any GemExploreServiceProtocol = GemExploreServiceMock(),
    ) -> ExploreSceneViewModel {
        ExploreSceneViewModel(
            service: service,
            preferences: .mock(),
            onSelectSearch: .none,
            onSelectAsset: .none,
        )
    }
}
