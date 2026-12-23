// Copyright (c). Gem Wallet. All rights reserved.

import Foundation

public enum Scenes {
    public struct CreateWallet: Hashable, Codable {
        public init() {}
    }

    public struct ImportWalletType: Hashable, Codable {
        public init() {}
    }

    public struct SecurityReminder: Hashable, Codable {
        public init() {}
    }

    public struct EnableAuthentication: Hashable, Codable {
        public init() {}
    }

    public struct Notifications: Hashable, Codable {
        public init() {}
    }

    public struct InAppNotifications: Hashable, Codable {
        public init() {}
    }

    public struct PriceAlerts: Hashable, Codable {
        public init() {}
    }

    public struct Chains: Hashable, Codable {
        public init() {}
    }

    public struct ServiceStatus: Hashable, Codable {
        public init() {}
    }

    public struct AboutUs: Hashable, Codable {
        public init() {}
    }

    public struct Developer: Hashable, Codable {
        public init() {}
    }

    public struct DeveloperPayments: Hashable, Codable {
        public init() {}
    }

    public struct Security: Hashable, Codable {
        public init() {}
    }

    public struct Currency: Hashable, Codable {
        public init() {}
    }

    public struct Preferences: Hashable, Codable {
        public init() {}
    }

    public struct Appearance: Hashable, Codable {
        public init() {}
    }

    public struct WalletConnect: Hashable, Codable {
        public init() {}
    }

    public struct SelectWallet: Hashable, Codable {
        public init() {}
    }

    public struct NetworksSelector: Hashable, Codable {
        public init() {}
    }

    public struct VerifyPhrase: Hashable, Codable {
        public init() {}
    }

    public struct WalletDetail: Hashable, Codable {
        public let wallet: Wallet

        public init(wallet: Wallet) {
            self.wallet = wallet
        }
    }

    public struct WalletImage: Hashable, Codable {
        public let wallet: Wallet

        public init(wallet: Wallet) {
            self.wallet = wallet
        }
    }

    public struct Chart: Hashable, Codable {
        public let asset: Primitives.Asset

        public init(asset: Primitives.Asset) {
            self.asset = asset
        }
    }

    public struct Asset: Hashable, Codable {
        public let asset: Primitives.Asset

        public init(asset: Primitives.Asset) {
            self.asset = asset
        }
    }

    public struct ChainSettings: Hashable, Codable {
        public let chain: Primitives.Chain

        public init(chain: Primitives.Chain) {
            self.chain = chain
        }
    }

    public struct NetworkAssets: Hashable, Codable {
        public let chain: Primitives.Chain

        public init(chain: Primitives.Chain) {
            self.chain = chain
        }
    }

    public struct Collections: Hashable, Codable, Sendable {
        public init() {}
    }

    public struct Collection: Hashable, Codable, Sendable {
        public let id: String

        public init(id: String) {
            self.id = id
        }
    }

    public struct UnverifiedCollections: Hashable, Codable, Sendable {
        public init() {}
    }

    public enum Collectible: Hashable, Codable, Sendable {
        case assetData(NFTAssetData)
        case assetId(NFTAssetId)

        public var assetId: NFTAssetId {
            switch self {
            case let .assetData(assetData): assetData.asset.id
            case let .assetId(assetId): assetId
            }
        }
    }

    public struct Perpetuals: Hashable, Codable {
        public init() {}
    }

    public struct MarketChart: Hashable, Codable {
        public let metric: MarketMetric

        public init(metric: MarketMetric) {
            self.metric = metric
        }
    }

    public struct AssetsResults: Hashable, Codable {
        public let searchQuery: String
        public let scope: WalletSearchTag
        public let title: String?

        public init(searchQuery: String, scope: WalletSearchTag, title: String? = nil) {
            self.searchQuery = searchQuery
            self.scope = scope
            self.title = title
        }
    }

    public struct Rewards: Hashable, Codable {
        public let code: String?

        public init(code: String? = nil) {
            self.code = code
        }
    }

    public struct Perpetual: Hashable, Codable {
        public let asset: Primitives.Asset

        public init(_ asset: Primitives.Asset) {
            self.asset = asset
        }

        public init(_ perpetualData: PerpetualData) {
            asset = perpetualData.asset
        }
    }

    public struct Transaction: Hashable, Codable {
        public let id: TransactionId

        public init(id: TransactionId) {
            self.id = id
        }
    }

    public struct AssetPriceAlert: Hashable, Codable {
        public let asset: Primitives.Asset

        public init(asset: Primitives.Asset) {
            self.asset = asset
        }
    }

    public struct Contacts: Hashable, Codable {
        public init() {}
    }

    public struct Contact: Hashable, Codable {
        public let contact: ContactData

        public init(contact: ContactData) {
            self.contact = contact
        }
    }

    public struct ContactAddress: Hashable, Codable {
        public let address: Primitives.ContactAddress

        public init(address: Primitives.ContactAddress) {
            self.address = address
        }
    }

    public struct FiatTransactions: Hashable, Codable {
        public init() {}
    }
}
