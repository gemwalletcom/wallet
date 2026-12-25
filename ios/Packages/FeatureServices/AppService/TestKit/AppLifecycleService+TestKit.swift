// Copyright (c). Gem Wallet. All rights reserved.

@testable import AppService
import ConnectionStatusService
import ConnectionStatusServiceTestKit
import Foundation
import protocol Gemstone.GemAppStartServiceProtocol
import protocol Gemstone.GemDeviceServiceProtocol
import protocol Gemstone.GemLightningServiceProtocol
import protocol Gemstone.GemPerpetualServiceProtocol
import protocol Gemstone.GemTransactionStateServiceProtocol
import class Gemstone.GemWalletSessionService
import protocol Gemstone.GemWalletSessionServiceProtocol
import GemstonePrimitivesTestKit
import GemstoneServicesTestKit
import Store
import StoreTestKit
import StreamService
import StreamServiceTestKit
import WalletConnectorService
import WalletConnectorServiceTestKit

public extension AppLifecycleService {
    static func mock(
        appStartService: any GemAppStartServiceProtocol = GemAppStartServiceMock(),
        walletConnector: any WalletConnectorServiceable = WalletConnectorServiceMock(),
        connectionStatusObserver: ConnectionStatusObserver = .mock(),
        deviceService: any GemDeviceServiceProtocol = GemDeviceServiceMock(),
        subscriptionsObserver: SubscriptionsObserver = .mock(),
        streamObserverService: StreamObserverService = .mock(),
        hyperliquidObserverService: PerpetualObserverMock = PerpetualObserverMock(),
        perpetualService: any GemPerpetualServiceProtocol = GemPerpetualServiceMock(),
        walletSessionService: any GemWalletSessionServiceProtocol = GemWalletSessionService.mock(),
        transactionStateService: any GemTransactionStateServiceProtocol = GemTransactionStateServiceMock(),
        lightningService: any GemLightningServiceProtocol = GemLightningServiceMock(),
    ) -> AppLifecycleService {
        AppLifecycleService(
            appStartService: appStartService,
            walletConnector: walletConnector,
            connectionStatusObserver: connectionStatusObserver,
            deviceService: deviceService,
            subscriptionsObserver: subscriptionsObserver,
            streamObserverService: streamObserverService,
            perpetualService: perpetualService,
            perpetualObserver: hyperliquidObserverService,
            walletSessionService: walletSessionService,
            transactionStateService: transactionStateService,
            lightningService: lightningService,
        )
    }
}
