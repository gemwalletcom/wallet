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

    var assetTab: TabItem {
        switch selectedTab {
        case .wallet, .explore, .activity: selectedTab
        case .settings: .wallet
        }
    }

    func path(for tab: TabItem) -> NavigationPathState {
        switch tab {
        case .wallet: wallet
        case .explore: explore
        case .activity: activity
        case .settings: settings
        }
    }

    func backToRoot(tab: TabItem) {
        if wallet.isEmpty {
            isPresentingWalletSearch = false
        }
        path(for: tab).reset()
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

    func append(_ scene: any Hashable & Codable, to tab: TabItem) {
        path(for: tab).append(scene)
        show(tab: tab)
    }

    func open(path: [any Hashable & Codable], in tab: TabItem) {
        self.path(for: tab).setPath(path)
        show(tab: tab)
    }

    private func show(tab: TabItem) {
        selectedTab = tab
        previousSelectedTab = tab
    }
}
