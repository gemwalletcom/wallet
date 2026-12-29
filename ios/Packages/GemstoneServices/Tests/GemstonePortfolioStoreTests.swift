// Copyright (c). Gem Wallet. All rights reserved.

@testable import GemstoneServices
import Primitives
import PrimitivesTestKit
@testable import Store
import StoreTestKit
import Testing

struct GemstonePortfolioStoreTests {
    private let wallet = Wallet.mock(id: .multicoin(address: "0xtest"), accounts: [.mock(chain: .cosmos), .mock(chain: .ethereum)])
    private let ethereum = AssetId.mock(chain: .ethereum)
    private let cosmos = AssetId.mock(chain: .cosmos)

    @Test
    func portfolioKeepsSoldAssetsAndLeavesOutHiddenOnes() async throws {
        let db = DB.mock(wallets: [wallet])
        let balanceStore = BalanceStore.mock(db: db)
        try balanceStore.addBalance(assetIds: [ethereum], isEnabled: true, for: wallet.id)
        try balanceStore.addBalance(assetIds: [cosmos], isEnabled: false, for: wallet.id)
        try balanceStore.updateBalances([.mock(assetId: ethereum, available: 0), .mock(assetId: cosmos, available: 5)], for: wallet.id)

        let assets = try await GemstonePortfolioStore(assetStore: .mock(db: db)).getPortfolioAssets(walletId: wallet.id)

        #expect(assets.map(\.asset.id) == [ethereum])
    }
}
