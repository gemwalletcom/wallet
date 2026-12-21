// Copyright (c). Gem Wallet. All rights reserved.

import Components
import enum Gemstone.GemConfirmDetails
import enum Gemstone.GemConfirmRowContent
import enum Gemstone.GemConfirmSection
import enum Gemstone.GemListRow
import PrimitivesComponents

extension GemConfirmRowContent {
    var itemModel: ConfirmTransferItemModel {
        switch self {
        case let .row(row): .row(row)
        case let .recipient(row): .recipient(row)
        case let .paymentAsset(title, symbol, link, assetIds): .paymentAsset(ListItemModel(title: title.text, subtitle: symbol), link: link, assetIds: assetIds)
        case let .details(details): details.itemModel
        }
    }

    var details: GemConfirmDetails? {
        switch self {
        case let .details(details): details
        case .row, .recipient, .paymentAsset: nil
        }
    }
}

extension GemConfirmSection {
    var details: GemConfirmDetails? {
        switch self {
        case let .details(rows): rows.lazy.compactMap(\.details).first
        case .header, .notice, .message, .warnings, .payload, .balanceChanges, .networkFee, .verification, .error: nil
        }
    }

    var payload: (primary: [GemListRow], secondary: [GemListRow])? {
        switch self {
        case let .payload(primary, secondary): (primary, secondary)
        case .header, .notice, .details, .message, .warnings, .balanceChanges, .networkFee, .verification, .error: nil
        }
    }
}
