// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.GemSearchScope
import Primitives

public extension WalletSearchTag {
    init(_ scope: GemSearchScope) {
        switch scope {
        case .all: self = .all
        case let .list(id): self = .list(id)
        }
    }

    var gemScope: GemSearchScope {
        switch self {
        case .all: .all
        case let .list(id): .list(id: id)
        }
    }
}
