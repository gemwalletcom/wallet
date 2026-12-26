// Copyright (c). Gem Wallet. All rights reserved.

import Primitives
import SwiftUI

struct WalletNavigationStack: View {
    @Environment(\.navigationPresenter) private var presenter
    @Environment(\.viewModelFactory) private var viewModelFactory

    let wallet: Wallet

    var body: some View {
        TabNavigationStack(tab: .wallet, wallet: wallet) {
            WalletNavigationView(
                model: viewModelFactory.walletScene(
                    wallet: wallet,
                    isPresentingSelectedAssetInput: presenter.isPresentingAssetInput,
                    isPresentingWallets: presenter.isPresentingWallets,
                    isPresentingSheet: presenter.isPresentingWalletSheet,
                ),
            )
            .id(wallet.id)
        }
    }
}
