// Copyright (c). Gem Wallet. All rights reserved.

import Primitives
import SwiftUI

struct ActivityNavigationStack: View {
    @Environment(\.viewModelFactory) private var viewModelFactory

    let wallet: Wallet

    var body: some View {
        TabNavigationStack(tab: .activity, wallet: wallet) {
            TransactionsNavigationView(
                model: viewModelFactory.transactionsScene(wallet: wallet, type: .all),
            )
            .id(wallet.id)
        }
    }
}
