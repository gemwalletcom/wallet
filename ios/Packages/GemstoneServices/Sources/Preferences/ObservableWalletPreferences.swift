// Copyright (c). Gem Wallet. All rights reserved.

import protocol Gemstone.GemInitialLoadObserver
import protocol Gemstone.GemWalletPreferencesServiceProtocol
import Observation

@Observable
public final class ObservableWalletPreferences: Sendable {
    public init(walletPreferencesService: any GemWalletPreferencesServiceProtocol) {
        walletPreferencesService.setInitialLoadObserver(observer: InitialLoadObserver(preferences: self))
    }

    @ObservationIgnored
    public var initialLoad: Void {
        access(keyPath: \.initialLoad)
    }

    public func reload() {
        withMutation(keyPath: \.initialLoad) {}
    }
}

private final class InitialLoadObserver: GemInitialLoadObserver, @unchecked Sendable {
    private weak var preferences: ObservableWalletPreferences?

    init(preferences: ObservableWalletPreferences) {
        self.preferences = preferences
    }

    func onInitialLoadChanged() {
        Task { @MainActor [weak preferences] in
            preferences?.reload()
        }
    }
}
