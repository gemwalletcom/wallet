// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import struct Gemstone.GemAddressRow
import enum Gemstone.GemConfirmError
import struct Gemstone.GemConfirmErrorInfo
import struct Gemstone.GemConfirmHeader
import enum Gemstone.GemConfirmRowContent
import enum Gemstone.GemConfirmRowLink
import enum Gemstone.GemListRow
import struct Gemstone.GemSwapDetails
import GemstonePrimitives
import Primitives
import PrimitivesComponents
import Swap
import SwiftUI

enum ConfirmTransferSectionType: String, Identifiable, Equatable {
    case header
    case notice
    case warnings
    case details
    case message
    case balanceChanges
    case payload
    case fee
    case error

    var id: String {
        rawValue
    }
}

public enum ConfirmTransferItem: Identifiable, Hashable, Sendable {
    case header
    case notice(GemListRow)
    case warnings([GemListRow])
    case row(Int, GemConfirmRowContent)
    case verification
    case message(String)
    case balanceChange(Int, GemListRow)
    case payload(primary: [GemListRow], secondary: [GemListRow])
    case networkFee
    case error(GemConfirmError, GemConfirmErrorInfo?)

    public var id: Self {
        self
    }
}

public enum ConfirmTransferItemModel {
    case header(GemConfirmHeader)
    case row(GemListRow)
    case recipient(GemAddressRow)
    case paymentAsset(ListItemModel, link: GemConfirmRowLink, assetIds: [AssetId])
    case message(String)
    case verification(ListItemModel)
    case swapDetails(GemSwapDetails)
    case networkFee(ListItemModel, link: GemConfirmRowLink)
    case perpetualDetails(PerpetualDetailsViewModel)
    case perpetualModifyPosition(GemListRow)
    case warnings([GemListRow])
    case payload(primary: [GemListRow], secondary: [GemListRow])
    case error(title: String, error: Error, onInfoAction: VoidAction)
    case empty
}

extension ListSection where T == ConfirmTransferItem {
    init(type: ConfirmTransferSectionType, title: String? = nil, _ items: [ConfirmTransferItem]) {
        self.init(type: type, title: title, values: items)
    }
}
