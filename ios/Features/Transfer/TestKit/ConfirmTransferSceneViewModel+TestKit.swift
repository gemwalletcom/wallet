// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemSubmitResult
import GemstonePrimitives
import GemstoneServicesTestKit
import Primitives
import PrimitivesTestKit
import Transfer

public extension ConfirmTransferSceneViewModel {
    static func mock(
        confirmation: GemConfirmationMock = GemConfirmationMock(),
        onComplete: ((GemSubmitResult) -> Void)? = nil,
    ) -> ConfirmTransferSceneViewModel {
        ConfirmTransferSceneViewModel(
            wallet: Wallet.mock(accounts: [.mock(chain: confirmation.current.transfer.chain)]),
            confirmation: confirmation,
            onComplete: onComplete,
        )
    }
}
