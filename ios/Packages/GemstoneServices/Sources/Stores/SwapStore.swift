// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import typealias Gemstone.AssetId
import enum Gemstone.GemAssetFilter
import struct Gemstone.GemSwapPair
import protocol Gemstone.GemSwapStore
import enum Gemstone.RecentActivityType
import func Gemstone.transactionSwapPair
import GemstonePrimitives
import Primitives
import Store

public final class GemstoneSwapStore: GemSwapStore, @unchecked Sendable {
    private let assetStore: AssetStore
    private let transactionStore: TransactionStore
    private let recentActivityStore: RecentActivityStore

    public init(
        assetStore: AssetStore,
        transactionStore: TransactionStore,
        recentActivityStore: RecentActivityStore,
    ) {
        self.assetStore = assetStore
        self.transactionStore = transactionStore
        self.recentActivityStore = recentActivityStore
    }

    public func getSwapPairs(walletId: WalletId) async throws -> [Gemstone.GemSwapPair] {
        try transactionStore.getTransactions(walletId: walletId, type: .swap)
            .compactMap { transactionSwapPair(transaction: $0.toGem()) }
    }

    public func getRecentAssetIds(walletId: WalletId, types: [Gemstone.RecentActivityType], filters: [GemAssetFilter], limit: Int) async throws -> [Gemstone.AssetId] {
        try recentActivityStore.getRecent(
            walletId: walletId,
            types: types.map { $0.toPrimitives() },
            limit: limit,
            filters: filters.map { $0.map() },
        ).map(\.asset.id)
    }

    public func getAssetIds(walletId: WalletId, filters: [GemAssetFilter], limit: Int) async throws -> [Gemstone.AssetId] {
        try assetStore.getAssetsData(
            walletId: walletId,
            filters: filters.map { $0.map() },
            limit: limit,
        ).map(\.asset.id)
    }
}
