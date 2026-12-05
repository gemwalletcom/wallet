// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import GRDB
import Primitives
import PrimitivesTestKit
@testable import Store
import StoreTestKit
import Testing

struct TransactionStoreTests {
    @Test func transactionsByStateAreKeyedByWallet() throws {
        let asset = AssetBasic.mock(asset: .mock(id: Chain.robinhood.assetId))
        let db = DB.mock(wallets: [.mock(accounts: [.mock(chain: asset.asset.chain)])], assets: [asset])
        let walletStore = WalletStore(db: db)
        let walletId = WalletId.single(chain: .robinhood, address: "0xsender")
        try walletStore.addWallet(.mock(id: walletId, type: .single, accounts: [.mock(chain: .robinhood, address: "0xsender")]))

        let store = TransactionStore(db: db)
        let transactionId = TransactionId(chain: .robinhood, hash: "hash")
        try store.addTransactions(walletId: walletId, transactions: [
            .mock(.mock(id: transactionId, assetId: Chain.robinhood.assetId, state: .pending, feeAssetId: Chain.robinhood.assetId)),
        ])

        let transactions = try store.getTransactions(states: [.pending])

        #expect(transactions.keys.contains(walletId))
        #expect(transactions[walletId]?.map(\.id) == [transactionId])
        #expect(try store.getTransactions(states: [.confirmed]).isEmpty)
    }

    @Test func stateUpdateWritesTheConfirmedValue() throws {
        let asset = AssetBasic.mock(asset: .mock(id: Chain.robinhood.assetId))
        let db = DB.mock(wallets: [.mock(accounts: [.mock(chain: asset.asset.chain)])], assets: [asset])
        let walletId = WalletId.single(chain: .robinhood, address: "0xsender")
        try WalletStore(db: db).addWallet(.mock(id: walletId, type: .single, accounts: [.mock(chain: .robinhood, address: "0xsender")]))
        let store = TransactionStore(db: db)
        let transactionId = TransactionId(chain: .robinhood, hash: "hash")
        try store.addTransactions(walletId: walletId, transactions: [
            .mock(.mock(id: transactionId, assetId: Chain.robinhood.assetId, state: .pending, feeAssetId: Chain.robinhood.assetId, value: "25000000")),
        ])

        let updated = try store.updateTransaction(walletId: walletId, transactionId: transactionId, state: .confirmed, fee: nil, value: "499590000", blockNumber: nil, metadata: nil, stateDetails: nil, assetIds: nil)

        #expect(updated == 1)
        #expect(try store.getTransactions(states: [.confirmed])[walletId]?.map(\.value) == ["499590000"])
    }

    @Test func stateUpdateWritesTheStateDetails() throws {
        let asset = AssetBasic.mock(asset: .mock(id: Chain.solana.assetId))
        let db = DB.mock(wallets: [.mock(accounts: [.mock(chain: asset.asset.chain)])], assets: [asset])
        let walletId = WalletId.single(chain: .solana, address: "sender")
        try WalletStore(db: db).addWallet(.mock(id: walletId, type: .single, accounts: [.mock(chain: .solana, address: "sender")]))
        let store = TransactionStore(db: db)
        let transactionId = TransactionId(chain: .solana, hash: "hash")
        try store.addTransactions(walletId: walletId, transactions: [
            .mock(.mock(id: transactionId, assetId: Chain.solana.assetId, state: .pending, feeAssetId: Chain.solana.assetId)),
        ])

        _ = try store.updateTransaction(
            walletId: walletId,
            transactionId: transactionId,
            state: .reverted,
            fee: nil,
            value: nil,
            blockNumber: nil,
            metadata: nil,
            stateDetails: .failed(TransactionFailedDetails(reason: .insufficientFee)),
            assetIds: nil,
        )

        #expect(try store.getTransactions(states: [.reverted])[walletId]?.map(\.stateDetails) == [.failed(TransactionFailedDetails(reason: .insufficientFee))])
    }

    @Test func assetAssociationsReplaced() throws {
        let btc = AssetId(chain: .bitcoin, tokenId: nil)
        let eth = AssetId(chain: .ethereum, tokenId: nil)
        let sol = AssetId(chain: .solana, tokenId: nil)

        let assets: [AssetBasic] = [
            .mock(asset: .mock(id: btc)),
            .mock(asset: .mock(id: eth)),
            .mock(asset: .mock(id: sol)),
        ]

        let db = DB.mock(wallets: [.mock(accounts: assets.map { .mock(chain: $0.asset.chain) })], assets: assets)
        let walletStore = WalletStore(db: db)
        let walletId = WalletId.multicoin(address: "test")
        try walletStore.addWallet(.mock(id: walletId, accounts: assets.map { Account.mock(chain: $0.asset.chain) }))

        let store = TransactionStore(db: db)
        let transactionId = TransactionId(chain: .ethereum, hash: "1")
        try store.addTransactions(walletId: walletId, transactions: [
            .mock(
                .mock(
                    id: transactionId,
                    assetId: btc,
                    type: .swap,
                    metadata: .encode(TransactionSwapMetadata.mock(
                        fromAsset: btc, fromValue: "100", toAsset: eth, toValue: "200",
                    )),
                ),
                assetIds: [btc, eth],
            ),
        ])

        try store.addTransactions(walletId: walletId, transactions: [
            .mock(
                .mock(
                    id: transactionId,
                    assetId: btc,
                    type: .swap,
                    metadata: .encode(TransactionSwapMetadata.mock(
                        fromAsset: btc, fromValue: "100", toAsset: sol, toValue: "300",
                    )),
                ),
                assetIds: [btc, sol],
            ),
        ])

        let assetIds = try store.getTransaction(walletId: walletId, transactionId: transactionId).assets.map(\.id)

        #expect(assetIds.count == 2)
        #expect(Set(assetIds) == Set([btc, sol]))
    }

    @Test func mergePreservesIdentityAndAssociationsWithinWallet() throws {
        let ethereum = Chain.ethereum.assetId
        let bitcoin = Chain.bitcoin.assetId
        let solana = Chain.solana.assetId
        let db = DB.mock(wallets: [.mock(accounts: [ethereum, bitcoin, solana].map { .mock(chain: $0.chain) })], assets: [ethereum, bitcoin, solana].map { .mock(asset: .mock(id: $0)) })
        let store = TransactionStore(db: db)
        let walletId = WalletId.mock()
        let otherWalletId = WalletId.multicoin(address: "other")
        try WalletStore(db: db).addWallet(.mock(id: otherWalletId))
        let sourceId = TransactionId(chain: .ethereum, hash: "pending")
        let targetId = TransactionId(chain: .ethereum, hash: "confirmed")
        let source = Transaction.mock(
            id: sourceId,
            assetId: ethereum,
            type: .swap,
            state: .pending,
            metadata: .encode(TransactionSwapMetadata.mock(fromAsset: ethereum, fromValue: "100", toAsset: bitcoin, toValue: "200")),
        )
        let target = Transaction.mock(
            id: targetId,
            assetId: ethereum,
            type: .swap,
            fee: "42",
            metadata: .encode(TransactionSwapMetadata.mock(fromAsset: ethereum, fromValue: "100", toAsset: solana, toValue: "300")),
        )
        let moved = [
            TransactionAssets.mock(source, assetIds: [ethereum, bitcoin]),
            TransactionAssets.mock(target, assetIds: [ethereum, solana]),
        ]
        try store.addTransactions(walletId: walletId, transactions: moved)
        try store.addTransactions(walletId: otherWalletId, transactions: moved)
        let storedSource = try store.getTransaction(walletId: walletId, transactionId: sourceId)
        let storedTarget = try store.getTransaction(walletId: walletId, transactionId: targetId)
        let sourceRecord = try #require(try db.dbPool.read {
            try TransactionRecord.filter(TransactionRecord.Columns.walletId == walletId.id)
                .filter(TransactionRecord.Columns.transactionId == sourceId.identifier).fetchOne($0)
        })

        try store.updateTransactionHash(walletId: walletId, transactionId: sourceId, hash: targetId.hash)
        try store.updateTransactionHash(walletId: walletId, transactionId: sourceId, hash: targetId.hash)
        try store.updateTransactionHash(walletId: walletId, transactionId: targetId, hash: targetId.hash)

        let result = try store.getTransaction(walletId: walletId, transactionId: targetId)
        #expect(result.recordId == storedSource.recordId)
        #expect(throws: RecordError.self) {
            try db.dbPool.read { try TransactionQuery(walletId: otherWalletId, key: .record(result.recordId)).fetch($0) }
        }
        #expect(result.transaction == storedTarget.transaction)
        #expect(Set(result.assets.map(\.id)) == Set([ethereum, solana]))
        #expect(try store.getTransaction(walletId: otherWalletId, transactionId: sourceId).transaction == storedSource.transaction)
        #expect(try store.getTransaction(walletId: otherWalletId, transactionId: targetId).transaction == storedTarget.transaction)
        try db.dbPool.read { db in
            let record = try TransactionRecord.filter(TransactionRecord.Columns.walletId == walletId.id).fetchOne(db)
            let count = try TransactionRecord.fetchCount(db)
            #expect(record?.id == sourceRecord.id)
            #expect(count == 3)
        }
    }
}
