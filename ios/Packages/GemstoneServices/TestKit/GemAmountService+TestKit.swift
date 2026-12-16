// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import class Gemstone.GemAmountService
import class Gemstone.GemApiClient
import class Gemstone.GemConfigService
import class Gemstone.GemPreferencesService
import class Gemstone.GemStaticApiClient
import class Gemstone.GemWalletSessionService
import GemstonePrimitivesTestKit
import GemstoneServices
import NativeProviderService
import StoreTestKit

public extension GemAmountService {
    static func mock(session: GemWalletSessionService = .mock()) -> GemAmountService {
        let preferences = GemPreferencesService(store: GemPreferencesStoreMock())
        return GemAmountService(
            preferences: preferences,
            session: session,
        )
    }
}
