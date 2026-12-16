// Copyright (c). Gem Wallet. All rights reserved.

import class Gemstone.GemWalletPreferencesService
import GemstonePrimitivesTestKit
import GemstoneServices

public extension ObservableWalletPreferences {
    static func mock() -> ObservableWalletPreferences {
        ObservableWalletPreferences(walletPreferencesService: GemWalletPreferencesService.mock())
    }
}
