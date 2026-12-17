// Copyright (c). Gem Wallet. All rights reserved.

import protocol Gemstone.GemSupportServiceProtocol
import GemstonePrimitivesTestKit
import GemstoneServices
import Primitives
import Support

public extension SupportChatSceneViewModel {
    static func mock(
        service: any GemSupportServiceProtocol = GemSupportServiceMock(),
        typing: ObservableSupportTyping = ObservableSupportTyping(),
        attachment: SupportAttachment? = nil,
    ) -> SupportChatSceneViewModel {
        SupportChatSceneViewModel(service: service, typing: typing, attachment: attachment)
    }
}
