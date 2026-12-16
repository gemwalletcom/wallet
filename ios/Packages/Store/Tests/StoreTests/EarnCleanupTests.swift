// Copyright (c). Gem Wallet. All rights reserved.

import GRDB
import Primitives
import PrimitivesTestKit
@testable import Store
import StoreTestKit
import Testing

struct EarnCleanupTests {
    @Test
    func openingRemovesStoredEarnAndKeepsStakes() throws {
        let db = DB.mock(chains: [.ethereum])
        let wallet = WalletId.multicoin(address: "0x1")
        try WalletStore(db: db).addWallet(.mock(id: wallet, accounts: [.mock(chain: .ethereum)]))
        try BalanceStore(db: db).addBalance(assetIds: [AssetId(chain: .ethereum)], isEnabled: true, for: wallet)
        try db.dbPool.write { db in
            try db.execute(sql: "UPDATE balances SET availableAmount = 2, earn = '4', earnAmount = 4")
            for (id, type) in [("yo", "earn"), ("everstake", "stake")] {
                try db.execute(
                    sql: "INSERT INTO stake_validators (id, assetId, validatorId, name, isActive, commission, apr, providerType) VALUES (?, 'ethereum', ?, ?, 1, 0, 5, ?)",
                    arguments: ["ethereum_\(id)", id, id, type],
                )
                try db.execute(
                    sql: "INSERT INTO stake_delegations (id, walletId, assetId, validatorId, state, balance, rewards, delegationId) VALUES (?, ?, 'ethereum', ?, 'active', '1', '0', ?)",
                    arguments: [id, wallet.id, "ethereum_\(id)", id],
                )
            }
        }

        try EarnCleanup.run(db.dbPool)

        #expect(try StakeStore(db: db).getValidators(assetId: AssetId(chain: .ethereum)).map(\.id) == ["everstake"])
        #expect(try StakeStore(db: db).getDelegationIds(walletId: wallet, assetId: AssetId(chain: .ethereum)) == ["everstake"])
        #expect(try db.dbPool.read { try Double.fetchOne($0, sql: "SELECT totalAmount FROM balances") } == 2)
    }
}
