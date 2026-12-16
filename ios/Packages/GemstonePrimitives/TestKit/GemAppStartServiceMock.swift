// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import struct Gemstone.GemAppStartFailure
import protocol Gemstone.GemAppStartServiceProtocol
import struct Gemstone.Wallet
import Primitives

public actor GemAppStartServiceMock: GemAppStartServiceProtocol {
    public private(set) var setupWalletIds: [WalletId] = []

    public init() {}

    public func run() async -> [GemAppStartFailure] {
        []
    }

    public func setupWallet(wallet: Gemstone.Wallet) async -> [GemAppStartFailure] {
        setupWalletIds.append(wallet.id)
        return []
    }

    public func setupWallets() async -> [GemAppStartFailure] {
        []
    }
}
