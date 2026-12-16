// Copyright (c). Gem Wallet. All rights reserved.

@testable import AppService
import AppServiceTestKit
import Foundation
import class Gemstone.GemWalletSessionService
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import Primitives
import PrimitivesTestKit
import Store
import StoreTestKit
import StreamServiceTestKit
import Testing
import WalletConnectorServiceTestKit
import WebSocketClientTestKit

struct AppLifecycleServiceTests {
    private let wallet = Wallet.mock(accounts: [.mock(chain: .hyperliquid)])

    @Test(.timeLimit(.minutes(1)))
    func aFailedDeviceSyncDoesNotEndTheAccountObservation() async {
        let db = DB.mock(wallets: [.mock(id: .mock(address: "first"), accounts: [.mock(chain: .ethereum)])])
        let synchronized = AsyncStream<Void>.makeStream()
        let device = GemDeviceServiceMock(syncError: AnyError("offline"), onSynchronize: { synchronized.continuation.yield(()) })
        let service = AppLifecycleService.mock(deviceService: device, subscriptionsObserver: SubscriptionsObserver(db: db.dbPool))
        let running = Task { await service.setupDeviceObserver() }
        let store = WalletStore(db: db)
        let changes = Task {
            for index in 0 ... .max where !Task.isCancelled {
                try? store.addWallet(.mock(id: .mock(address: "wallet-\(index)"), accounts: [.mock(chain: .ethereum, address: "wallet-\(index)")]))
                try? await Task.sleep(for: .milliseconds(20))
            }
        }

        var synchronizations = synchronized.stream.makeAsyncIterator()
        await synchronizations.next()
        await synchronizations.next()
        changes.cancel()
        running.cancel()

        #expect(await device.synchronizeIfNeededCalls >= 2)
    }

    @Test
    func updateWalletSetsUpAndRefreshesTheCurrentWallet() async throws {
        let appStart = GemAppStartServiceMock()
        let service = try AppLifecycleService.mock(
            appStartService: appStart,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )

        await service.updateWallet()

        #expect(await appStart.setupWalletIds == [wallet.id])
        #expect(await appStart.refreshWalletIds == [wallet.id])
    }

    @Test
    func updateWalletConnectsWhenCoreSaysSo() async throws {
        let observer = PerpetualObserverMock()
        let service = try AppLifecycleService.mock(
            hyperliquidObserverService: observer,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )
        await service.onScenePhase(.active)

        await service.updateWallet()

        #expect(await observer.isConnected == true)
    }

    @Test
    func updateWalletSkipsWhenCoreDeclines() async throws {
        let observer = PerpetualObserverMock()
        let perpetuals = GemPerpetualServiceMock()
        let service = try AppLifecycleService.mock(
            hyperliquidObserverService: observer,
            perpetualService: perpetuals,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )
        perpetuals.connects = false
        await service.onScenePhase(.active)

        await service.updateWallet()

        #expect(await observer.isConnected == false)
    }

    @Test
    func updateWalletDisconnectsWhenCoreStopsConnecting() async throws {
        let observer = PerpetualObserverMock()
        let perpetuals = GemPerpetualServiceMock()
        let service = try AppLifecycleService.mock(
            hyperliquidObserverService: observer,
            perpetualService: perpetuals,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )
        await service.onScenePhase(.active)

        perpetuals.connects = false
        await service.updateWallet()

        #expect(await observer.isConnected == false)
    }

    @Test
    func updatePerpetualConnectionDisconnectsWhenEnablementFails() async throws {
        let observer = PerpetualObserverMock()
        let perpetuals = GemPerpetualServiceMock()
        let service = try AppLifecycleService.mock(
            hyperliquidObserverService: observer,
            perpetualService: perpetuals,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )
        await service.onScenePhase(.active)

        perpetuals.enablementError = AnyError("disk")
        await service.updatePerpetualConnection()

        #expect(await observer.isConnected == false)
    }

    @Test
    func updateWalletDisconnectsWhenNoCurrentWallet() async throws {
        let observer = PerpetualObserverMock()
        let session = try GemWalletSessionService.mock(wallet: wallet)
        let service = AppLifecycleService.mock(hyperliquidObserverService: observer, walletSessionService: session)
        await service.onScenePhase(.active)

        try session.setCurrentWalletId(walletId: nil)
        await service.updateWallet()

        #expect(await observer.isConnected == false)
    }

    @Test
    func updatePerpetualConnectionDisconnectsWhenDisabled() async throws {
        let observer = PerpetualObserverMock()
        let perpetuals = GemPerpetualServiceMock()
        let service = try AppLifecycleService.mock(
            hyperliquidObserverService: observer,
            perpetualService: perpetuals,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )
        await service.onScenePhase(.active)

        perpetuals.isPerpetualEnabled = false
        await service.updatePerpetualConnection()

        #expect(await observer.isConnected == false)
    }

    @Test
    func updatePerpetualConnectionUpdatesMarketsWhenEnabled() async {
        let perpetuals = GemPerpetualServiceMock()
        let service = AppLifecycleService.mock(perpetualService: perpetuals)

        await service.updatePerpetualConnection()

        #expect(perpetuals.syncMarketsCount == 1)
        #expect(perpetuals.clearMarketsCount == 0)
    }

    @Test
    func updatePerpetualConnectionClearsMarketsWhenDisabled() async throws {
        let perpetuals = GemPerpetualServiceMock()
        perpetuals.isPerpetualEnabled = false
        let service = AppLifecycleService.mock(perpetualService: perpetuals)

        await service.updatePerpetualConnection()

        #expect(perpetuals.clearMarketsCount == 1)
        #expect(try perpetuals.marketsUpdatedAt() == nil)
    }

    @Test
    func updateWalletLoadsMarketsThatWereNeverSynced() async throws {
        let perpetuals = GemPerpetualServiceMock()
        let service = try AppLifecycleService.mock(
            perpetualService: perpetuals,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )

        await service.updateWallet()

        #expect(perpetuals.syncMarketsCount == 1, "a wallet switch loads markets that were never synced")
        #expect(perpetuals.clearMarketsCount == 0)
    }

    @Test(.timeLimit(.minutes(1)))
    func startConnectsBeforeTheSceneIsActive() async throws {
        let opens = AsyncStream<Void>.makeStream()
        let observer = PerpetualObserverMock()
        let walletConnector = WalletConnectorServiceMock(hasSessions: true)
        let service = try AppLifecycleService.mock(
            walletConnector: walletConnector,
            streamObserverService: .mock(webSocket: WebSocketConnectionMock(onConnect: { opens.continuation.yield(()) })),
            hyperliquidObserverService: observer,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )

        await service.start()

        var connections = opens.stream.makeAsyncIterator()
        _ = await connections.next()
        #expect(await walletConnector.isSetup)
        #expect(await observer.isConnected)
        await service.onScenePhase(.background)
    }

    @Test
    func startSetsUpTheCurrentWallet() async throws {
        let appStart = GemAppStartServiceMock()
        let service = try AppLifecycleService.mock(
            appStartService: appStart,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )

        await service.start()

        #expect(await appStart.setupWalletIds == [wallet.id])
        await service.onScenePhase(.background)
    }

    @Test
    func startStaysDisconnectedWhenTheAppIsInBackground() async throws {
        let observer = PerpetualObserverMock()
        let walletConnector = WalletConnectorServiceMock(hasSessions: true)
        let transactions = GemTransactionStateServiceMock()
        let service = try AppLifecycleService.mock(
            walletConnector: walletConnector,
            hyperliquidObserverService: observer,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
            transactionStateService: transactions,
        )

        await service.onScenePhase(.background)
        await service.start()

        #expect(transactions.trackPendingCalls == 0)
        #expect(await walletConnector.isSetup == false)
        #expect(await observer.isConnected == false)
    }

    @Test
    func activeAfterStartConnectsOnce() async {
        let transactions = GemTransactionStateServiceMock()
        let service = AppLifecycleService.mock(transactionStateService: transactions)

        await service.start()
        await service.onScenePhase(.inactive)
        await service.onScenePhase(.active)

        #expect(transactions.trackPendingCalls == 1)
        await service.onScenePhase(.background)
    }

    @Test
    func foregroundAfterBackgroundReconnects() async throws {
        let observer = PerpetualObserverMock()
        let transactions = GemTransactionStateServiceMock()
        let service = try AppLifecycleService.mock(
            hyperliquidObserverService: observer,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
            transactionStateService: transactions,
        )
        await service.start()

        await service.onScenePhase(.background)
        #expect(await observer.isConnected == false)
        await service.onScenePhase(.active)

        #expect(transactions.trackPendingCalls == 2)
        #expect(await observer.isConnected)
        await service.onScenePhase(.background)
    }

    @Test
    func updateWalletKeepsPerpetualDisconnectedInBackground() async throws {
        let observer = PerpetualObserverMock()
        let service = try AppLifecycleService.mock(
            hyperliquidObserverService: observer,
            walletSessionService: GemWalletSessionService.mock(wallet: wallet),
        )
        await service.onScenePhase(.active)
        await service.onScenePhase(.background)

        await service.updateWallet()

        #expect(await observer.isConnected == false)
    }
}
