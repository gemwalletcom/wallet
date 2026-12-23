// Copyright (c). Gem Wallet. All rights reserved.

import Primitives
import SwiftUI
import Wallet

struct SearchNavigationView<Content: View>: View {
    @Environment(\.navigationRouter) private var navigationRouter
    @Environment(\.navigationState) private var navigationState
    @Environment(\.navigationPresenter) private var presenter
    @Environment(\.viewModelFactory) private var viewModelFactory

    private let tab: TabItem
    private let wallet: Wallet
    private let content: Content

    init(tab: TabItem, wallet: Wallet, @ViewBuilder content: () -> Content) {
        self.tab = tab
        self.wallet = wallet
        self.content = content()
    }

    var body: some View {
        let isSearching = navigationState.isSearching(in: tab)
        ZStack {
            content
                .opacity(isSearching ? 0 : 1)

            if isSearching {
                WalletSearchScene(
                    model: viewModelFactory.walletSearchScene(
                        wallet: wallet,
                        onDismissSearch: { navigationState.setSearching(false, in: tab) },
                        onSelectAssetAction: navigationRouter.openAsset,
                        onAddToken: { presenter.sheet.wrappedValue = .wallet(.addAsset) },
                    ),
                )
                .transition(.opacity)
            }
        }
    }
}
