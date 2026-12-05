// Copyright (c). Gem Wallet. All rights reserved.

import Components
import SwiftUI

@Observable
final class NavigationStateManager: Sendable {
    @MainActor
    var wallet = NavigationPathState()
    @MainActor
    var explore = NavigationPathState()
    @MainActor
    var activity = NavigationPathState()
    @MainActor
    var settings = NavigationPathState()

    @MainActor
    var selectedTab: TabItem = .wallet
    @MainActor
    var previousSelectedTab: TabItem = .wallet

    @MainActor
    var isPresentingWalletSearch = false

    @MainActor
    var pendingWalletPath: [any Hashable & Codable] = []

    init() {}
}

// MARK: - Business Logic

@MainActor
extension NavigationStateManager {
    func select(tab: TabItem) {
        selectedTab = tab
        guard tab != previousSelectedTab else {
            backToRoot(tab: tab)
            return
        }
        previousSelectedTab = selectedTab
    }

    func backToRoot(tab: TabItem) {
        if wallet.isEmpty {
            isPresentingWalletSearch = false
        }

        switch tab {
        case .wallet: wallet.reset()
        case .explore: explore.reset()
        case .activity: activity.reset()
        case .settings: settings.reset()
        }
    }

    func reset() {
        for tabItem in TabItem.allCases {
            backToRoot(tab: tabItem)
        }
        selectedTab = .wallet
        isPresentingWalletSearch = false
        wallet.setPath(pendingWalletPath)
        pendingWalletPath = []
    }

    func appendWallet(_ scene: any Hashable & Codable) {
        wallet.append(scene)
        selectedTab = .wallet
        previousSelectedTab = .wallet
    }

    func openWallet(path: [any Hashable & Codable]) {
        wallet.setPath(path)
        selectedTab = .wallet
        previousSelectedTab = .wallet
    }

    func openWalletSearch() {
        openWallet(path: [])
        isPresentingWalletSearch = true
    }
}
