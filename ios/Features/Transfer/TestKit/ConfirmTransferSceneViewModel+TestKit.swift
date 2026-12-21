// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.GemSubmitResult
import struct Gemstone.GemTransferData
import GemstonePrimitivesTestKit
import GemstoneServicesTestKit
import Primitives
import PrimitivesTestKit
import Transfer

public extension ConfirmTransferSceneViewModel {
    static func mock(
        request: ConfirmTransferRequest? = nil,
        data: GemTransferData = .mock(),
        confirmation: GemConfirmationMock? = nil,
        onComplete: ((GemSubmitResult) -> Void)? = nil,
    ) -> ConfirmTransferSceneViewModel {
        ConfirmTransferSceneViewModel(
            request: request ?? .mock(data: data),
            wallet: Wallet.mock(accounts: [.mock(chain: data.chain)]),
            confirmation: confirmation ?? GemConfirmationMock(current: .mock(transfer: data)),
            onComplete: onComplete,
        )
    }
}
