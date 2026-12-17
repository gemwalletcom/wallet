// Copyright (c). Gem Wallet. All rights reserved.

import ConnectionStatusService
import Foundation
import struct Gemstone.GemAppStartFailure
import protocol Gemstone.GemAppStartServiceProtocol
import protocol Gemstone.GemDeviceServiceProtocol
import protocol Gemstone.GemLightningServiceProtocol
import protocol Gemstone.GemPerpetualServiceProtocol
import protocol Gemstone.GemTransactionStateServiceProtocol
import protocol Gemstone.GemWalletSessionServiceProtocol
import struct Gemstone.Wallet
import GemstonePrimitives
import GemstoneServices
import Primitives
import Store
import StreamService
import SwiftUI
import WalletConnectorService

public actor AppLifecycleService: Sendable {
    private let appStartService: any GemAppStartServiceProtocol
    private let walletConnector: any WalletConnectorServiceable
    private let connectionStatusObserver: ConnectionStatusObserver
    private let deviceService: any GemDeviceServiceProtocol
    private let subscriptionsObserver: SubscriptionsObserver
    private let streamObserverService: StreamObserverService
    private let perpetualService: any GemPerpetualServiceProtocol
    private let perpetualObserver: any PerpetualObservable
    private let walletSessionService: any GemWalletSessionServiceProtocol
    private let transactionStateService: any GemTransactionStateServiceProtocol
    private let lightningService: any GemLightningServiceProtocol
    private var scenePhase: ScenePhase?
    private var isForeground = false

    public init(
        appStartService: any GemAppStartServiceProtocol,
        walletConnector: any WalletConnectorServiceable,
        connectionStatusObserver: ConnectionStatusObserver,
        deviceService: any GemDeviceServiceProtocol,
        subscriptionsObserver: SubscriptionsObserver,
        streamObserverService: StreamObserverService,
        perpetualService: any GemPerpetualServiceProtocol,
        perpetualObserver: any PerpetualObservable,
        walletSessionService: any GemWalletSessionServiceProtocol,
        transactionStateService: any GemTransactionStateServiceProtocol,
        lightningService: any GemLightningServiceProtocol,
    ) {
        self.appStartService = appStartService
        self.walletConnector = walletConnector
        self.connectionStatusObserver = connectionStatusObserver
        self.deviceService = deviceService
        self.subscriptionsObserver = subscriptionsObserver
        self.streamObserverService = streamObserverService
        self.perpetualService = perpetualService
        self.perpetualObserver = perpetualObserver
        self.walletSessionService = walletSessionService
        self.transactionStateService = transactionStateService
        self.lightningService = lightningService
    }

    public nonisolated func launch() {
        Task.detached(priority: .userInitiated) { await self.start() }
        Task.detached(priority: .utility) { await self.setupDeviceObserver() }
        Task.detached(priority: .utility) { [appStartService] in
            await logFailures(appStartService.run())
        }
    }

    public func updateWallet() async {
        async let perpetual: () = syncPerpetual()
        async let wallet: () = setupWallet()
        _ = await (perpetual, wallet)
    }

    public func updatePerpetualConnection() async {
        await syncPerpetual()
    }

    public func openLightning() async {
        do {
            try await lightningService.openEnabled()
        } catch {
            debugLog("AppLifecycleService lightning open error: \(error)")
        }
    }

    public func onScenePhase(_ phase: ScenePhase) async {
        scenePhase = phase
        switch phase {
        case .active:
            debugLog("AppLifecycleService: App active — connecting observers")
            await enterForeground()
        case .background:
            debugLog("AppLifecycleService: App background — disconnecting observers")
            await enterBackground()
        case .inactive:
            debugLog("AppLifecycleService: App inactive")
        @unknown default:
            break
        }
    }
}

// MARK: - Internal

extension AppLifecycleService {
    func start() async {
        await ensureCurrentWallet()
        async let foreground: () = enterForeground()
        async let wallet: () = setupWallet()
        _ = await (foreground, wallet)
    }

    func setupDeviceObserver() async {
        do {
            for try await _ in subscriptionsObserver.observe().dropFirst() {
                do {
                    try await deviceService.synchronizeIfNeeded()
                } catch {
                    debugLog("AppLifecycleService device sync error: \(error)")
                }
            }
        } catch {
            debugLog("AppLifecycleService setupDeviceObserver error: \(error)")
        }
    }
}

// MARK: - Private

extension AppLifecycleService {
    private func enterForeground() async {
        guard scenePhase != .background, !isForeground else { return }
        isForeground = true
        await connectObservers()
    }

    private func enterBackground() async {
        guard isForeground else { return }
        isForeground = false
        await disconnectObservers()
    }

    private func ensureCurrentWallet() async {
        do {
            _ = try await walletSessionService.ensureCurrentWallet()
        } catch {
            debugLog("AppLifecycleService current wallet recovery failed: \(error)")
        }
    }

    private func setupWallet() async {
        let wallet = await currentWallet()
        if let wallet {
            await logFailures(appStartService.setupWallet(wallet: wallet))
        }
        async let session: () = streamObserverService.updateSession()
        async let refresh: () = refreshWallet(wallet)
        _ = await (session, refresh)
    }

    private func currentWallet() async -> Wallet? {
        do {
            return try await walletSessionService.getCurrentWallet()
        } catch {
            debugLog("AppLifecycleService setupWallet error: \(error)")
            return nil
        }
    }

    private func refreshWallet(_ wallet: Wallet?) async {
        guard let wallet else { return }
        await logFailures(appStartService.refreshWallet(wallet: wallet))
    }

    private func connectObservers() async {
        async let connection: () = connectionStatusObserver.start()
        async let stream: () = streamObserverService.connect()
        async let walletConnect: () = connectWalletConnect()
        async let perpetual: () = syncPerpetual()
        async let pending: () = trackPendingTransactions()
        _ = await (connection, stream, walletConnect, perpetual, pending)
    }

    private func connectWalletConnect() async {
        do {
            if try await walletConnector.hasSessions() {
                try await walletConnector.setup()
            }
            try await walletConnector.connect()
        } catch {
            debugLog("AppLifecycleService walletConnect connect error: \(error)")
        }
    }

    private func trackPendingTransactions() async {
        do {
            try await transactionStateService.trackPending()
        } catch {
            debugLog("AppLifecycleService pending tracking error: \(error)")
        }
    }

    private func syncPerpetual() async {
        let wallet = await (try? walletSessionService.getCurrentWallet())?.toPrimitives()
        let connect: Bool
        do {
            connect = try await perpetualService.syncEnablement(wallet: wallet?.toGem())
        } catch {
            debugLog("AppLifecycleService perpetual enablement error: \(error)")
            connect = false
        }
        await updatePerpetualObserver(wallet: wallet, connect: connect && isForeground)
    }

    private func updatePerpetualObserver(wallet: Primitives.Wallet?, connect: Bool) async {
        if connect, let wallet {
            await perpetualObserver.setup(for: wallet)
        } else {
            await perpetualObserver.disconnect()
        }
    }

    private func disconnectObservers() async {
        transactionStateService.stopTracking()
        async let connection: () = connectionStatusObserver.stop()
        async let price: () = streamObserverService.disconnect()
        async let walletConnect: () = walletConnector.disconnect()
        async let perpetual: () = perpetualObserver.disconnect()
        _ = await (connection, price, walletConnect, perpetual)
    }
}

private func logFailures(_ failures: [GemAppStartFailure]) {
    for failure in failures {
        debugLog("app start \(failure.step) failed: \(failure.message)")
    }
}
