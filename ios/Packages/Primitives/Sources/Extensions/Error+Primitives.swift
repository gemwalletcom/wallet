// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import Security

public extension Error {
    var isAuthenticationCancelled: Bool {
        isSecurityError(status: errSecUserCanceled)
    }

    var isAuthenticationFailed: Bool {
        isSecurityError(status: errSecAuthFailed)
    }

    private func isSecurityError(status: OSStatus) -> Bool {
        let error = self as NSError
        return error.domain == NSOSStatusErrorDomain && error.code == Int(status)
    }
}
