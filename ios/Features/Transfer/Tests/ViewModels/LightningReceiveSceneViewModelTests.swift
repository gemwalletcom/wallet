// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import struct Gemstone.GemLightningReceive
import enum Gemstone.GemServiceError
import GemstonePrimitivesTestKit
import GemstoneServicesTestKit
import PrimitivesComponents
import Testing
@testable import Transfer
import TransferTestKit

@MainActor
struct LightningReceiveSceneViewModelTests {
    @Test
    func aLockedWalletAsksToUnlockAndAnyOtherFailureIsUnavailable() async {
        let locked = GemLightningServiceMock()
        locked.receiveError = GemServiceError.Cancelled
        let unavailable = GemLightningServiceMock()
        unavailable.receiveError = GemServiceError.Core(msg: "storage")
        let lockedModel = LightningReceiveSceneViewModel.mock(service: locked)
        let unavailableModel = LightningReceiveSceneViewModel.mock(service: unavailable)

        await lockedModel.onLoad()
        await unavailableModel.onLoad()

        #expect(lockedModel.state == .locked)
        #expect(unavailableModel.state == .unavailable)
    }

    @Test
    func anExpiredInvoiceIsReplacedAndAReceivedPaymentCompletes() async {
        let service = GemLightningServiceMock()
        var completed: ToastMessage?
        let model = LightningReceiveSceneViewModel.mock(service: service, onComplete: { completed = $0 })
        await model.onLoad()

        service.receiveState = .expired
        await model.onRefresh()
        #expect(service.receiveCount == 2)
        #expect(completed == nil)

        service.receiveState = .received
        await model.onRefresh()
        #expect(completed != nil)
    }

    @Test
    func theInvoiceShowsTheDayItExpires() {
        let expiresAt = Date(timeIntervalSince1970: 1_800_000_000)
        let text = LightningReceiveSceneViewModel.mock().expirationText(.mock(expiresAt: expiresAt))

        #expect(text == "Expiration: \(TransactionDateFormatter(date: expiresAt).section)")
    }
}
