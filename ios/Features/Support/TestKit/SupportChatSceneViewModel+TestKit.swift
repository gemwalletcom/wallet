// Copyright (c). Gem Wallet. All rights reserved.

import protocol Gemstone.GemSupportServiceProtocol
import GemstonePrimitivesTestKit
import GemstoneServices
import Primitives
import PrimitivesTestKit
import Support

public extension SupportChatSceneViewModel {
    static func mock(
        service: any GemSupportServiceProtocol = GemSupportServiceMock(),
        typing: ObservableSupportTyping = ObservableSupportTyping(),
        walletId: WalletId = .mock(),
    ) -> SupportChatSceneViewModel {
        SupportChatSceneViewModel(service: service, typing: typing, walletId: walletId)
    }
}
