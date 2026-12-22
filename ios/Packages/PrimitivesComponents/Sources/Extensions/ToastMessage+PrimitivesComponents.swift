// Copyright (c). Gem Wallet. All rights reserved.

import Components
import enum Gemstone.GemServiceError
import struct Gemstone.GemSubmitResult
import struct Gemstone.GemToast
import GemstonePrimitives
import Localization
import Primitives
import Style

public extension ToastMessage {
    init(toast: GemToast) {
        self.init(title: toast.text.text, image: toast.icon.systemImage)
    }

    static func transfer(_ result: GemSubmitResult) -> ToastMessage? {
        switch result.message {
        case let .warning(text): .error(text.text)
        case let .confirmed(text): .success(text.text)
        case nil: nil
        }
    }

    static func copy(_ message: String) -> ToastMessage {
        ToastMessage(title: message, image: SystemImage.copy)
    }

    static func addedToWallet() -> ToastMessage {
        ToastMessage(title: Localized.Asset.addedToWallet, image: SystemImage.plusCircle)
    }

    static func priceAlert(message: String) -> ToastMessage {
        ToastMessage(title: message, image: SystemImage.bellFill)
    }

    static func success(_ message: String) -> ToastMessage {
        ToastMessage(title: message, image: SystemImage.checkmark)
    }

    static func error(_ message: String) -> ToastMessage {
        ToastMessage(title: message, image: SystemImage.xmarkCircle)
    }

    static func error(_ error: any Error) -> ToastMessage {
        .error((error as? GemServiceError)?.localizedDescription ?? Localized.Errors.errorOccurred)
    }
}
