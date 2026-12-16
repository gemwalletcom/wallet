// Copyright (c). Gem Wallet. All rights reserved.

import GRDB
import Primitives

public struct ValidatorsQuery: DatabaseQueryable {
    private let chain: Chain

    public init(chain: Chain) {
        self.chain = chain
    }

    public func fetch(_ db: Database) throws -> [DelegationValidator] {
        try StakeValidatorRecord
            .filter(StakeValidatorRecord.Columns.assetId == chain.assetId.identifier)
            .fetchAll(db)
            .map(\.validator)
    }
}
