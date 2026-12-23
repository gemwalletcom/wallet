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
    private var searchingTabs: Set<TabItem> = []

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
        if path(for: tab).isEmpty {
            setSearching(false, in: tab)
        }
        path(for: tab).reset()
    }

    func reset() {
        for tabItem in TabItem.allCases {
            backToRoot(tab: tabItem)
        }
        selectedTab = .wallet
        searchingTabs = []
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

    func isSearching(in tab: TabItem) -> Bool {
        searchingTabs.contains(tab)
    }

    func setSearching(_ isSearching: Bool, in tab: TabItem) {
        if isSearching {
            searchingTabs.insert(tab)
        } else {
            searchingTabs.remove(tab)
        }
    }

    private func show(tab: TabItem) {
        selectedTab = tab
        previousSelectedTab = tab
    }
}
