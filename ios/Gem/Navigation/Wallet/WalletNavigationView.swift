// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Localization
import PrimitivesComponents
import Store
import SwiftUI
import Wallet

struct WalletNavigationView: View {
    @Environment(\.navigationRouter) private var navigationRouter
    @Environment(\.navigationState) private var navigationState

    @State private var model: WalletSceneViewModel

    init(model: WalletSceneViewModel) {
        _model = State(initialValue: model)
    }

    var body: some View {
        let isSearching = navigationState.isSearching(in: .wallet)
        return SearchNavigationView(tab: .wallet, wallet: model.wallet) {
            WalletScene(model: model)
        }
        .bindQuery(
            model.walletQuery,
            model.assetsQuery,
            model.bannersQuery,
            model.fiatValuesQuery,
            model.perpetualBalanceQuery,
            model.collectionsQuery,
        )
        .navigationTitle(Localized.Wallet.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbar {
            ToolbarItem(placement: .principal) {
                if !isSearching {
                    WalletBarView(
                        row: model.walletRow,
                        action: model.onSelectWalletBar,
                    )
                    .liquidGlass()
                }
            }
            if !isSearching {
                ToolbarItem(placement: .navigationBarLeading) {
                    Button(action: model.onSelectScanner) {
                        model.scannerImage
                    }
                    .accessibilityIdentifier("scan")
                }
                ToolbarSearchItem(action: onSelectSearch)
            }
        }
        .scanReceiveSheet(isPresented: $model.isPresentingScanner, action: onScan)
        .safariSheet(url: $model.isPresentingUrl)
        .toast(message: $model.isPresentingToastMessage)
    }
}

// MARK: - Actions

extension WalletNavigationView {
    private func onSelectSearch() {
        navigationState.setSearching(true, in: .wallet)
    }

    private func onScan(_ code: String) {
        Task { await navigationRouter.open(code: code) }
    }
}
