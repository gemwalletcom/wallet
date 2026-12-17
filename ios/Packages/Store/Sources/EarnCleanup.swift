// Copyright (c). Gem Wallet. All rights reserved.

import GRDB

enum EarnCleanup {
    static func run(_ writer: some DatabaseWriter) throws {
        try writer.write { db in
            try db.execute(sql: "DELETE FROM \(StakeValidatorRecord.databaseTableName) WHERE providerType = 'earn'")
            try db.execute(sql: "UPDATE \(BalanceRecord.databaseTableName) SET earn = '0', earnAmount = 0 WHERE earnAmount != 0")
        }
    }
}
