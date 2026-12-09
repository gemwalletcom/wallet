// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import Gemstone
import GemstonePrimitives
@testable import GemstoneServices
import Primitives
import PrimitivesTestKit

extension LocalKeystore {
    func exportedPrivateKey(wallet: Primitives.Wallet, chain: Primitives.Chain) async throws -> String {
        let password = try await getPassword()
        let account = Account.mock(chain: chain).toGem()
        return try withV4Password(keystore: gemKeystore, password) { password in
            try gemKeystore.exportPrivateKey(keystoreId: gemKeystore.keystoreId(walletId: wallet.id.id), account: account, password: password)
        }
    }

    func exportedWords(wallet: Primitives.Wallet) async throws -> [String] {
        let password = try await getPassword()
        return try withV4Password(keystore: gemKeystore, password) { password in
            try gemKeystore.exportRecoveryPhrase(keystoreId: gemKeystore.keystoreId(walletId: wallet.id.id), password: password)
        }
    }
}

private func withV4Password<T>(
    keystore: GemKeystore,
    _ password: String,
    _ operation: (Data) throws -> T,
) throws -> T {
    var passwordBytes = keystore.decodePassword(password: password)
    defer { passwordBytes.zeroize() }
    return try operation(passwordBytes)
}
