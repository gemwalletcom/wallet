// Copyright (c). Gem Wallet. All rights reserved.

import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import Observation
import Primitives
import PrimitivesTestKit
@testable import Store
import StoreTestKit
import Testing
@testable import Wallet
import WalletTestKit

@MainActor
struct WalletSceneViewModelTests {
    @Test(.timeLimit(.minutes(1)))
    func renameNotifiesWalletBar() async throws {
        let wallet = Wallet.mock(id: .multicoin(address: "0x1"), name: "First")
        let db = DB.mock(wallets: [wallet])
        let store = WalletStore.mock(db: db)

        let model = WalletSceneViewModel.mock(wallet: wallet, db: db)

        #expect(model.walletRow.name == "First")

        try store.renameWallet(wallet.id, name: "Renamed")
        while model.wallet.name != "Renamed" {
            await withCheckedContinuation { changed in
                withObservationTracking { _ = model.wallet } onChange: { changed.resume() }
            }
        }

        #expect(model.walletRow.name == "Renamed")
    }

    @Test(.timeLimit(.minutes(1)))
    func theLoadingRowEndsWhenCoreReportsTheFirstLoadAndTheScreenNeverRefreshes() async {
        let service = GemWalletHomeServiceMock()
        service.showsLoading = true
        let walletPreferences = ObservableWalletPreferences.mock()
        let model = WalletSceneViewModel.mock(service: service, observableWalletPreferences: walletPreferences)

        model.loadOnce()
        #expect(model.isLoadingAssets)
        #expect(service.refreshCount == 0)

        service.showsLoading = false
        await withCheckedContinuation { changed in
            withObservationTracking { _ = model.isLoadingAssets } onChange: { changed.resume() }
            walletPreferences.reload()
        }

        #expect(model.isLoadingAssets == false)
    }

    @Test(.timeLimit(.minutes(1)))
    func theWalletRefreshEndsWhileNftsAreStillLoading() async {
        let service = GemWalletHomeServiceMock()
        let (started, startedContinuation) = AsyncStream<Void>.makeStream()
        let (gate, release) = AsyncStream<Void>.makeStream()
        service.nftRefresh = {
            startedContinuation.yield()
            for await _ in gate {}
        }
        let model = WalletSceneViewModel.mock(service: service)

        model.loadOnce()
        #expect(model.isLoadingAssets == false)

        for await _ in started {
            break
        }
        release.finish()
    }
}
