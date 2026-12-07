// Copyright (c). Gem Wallet. All rights reserved.

import Foundation
import struct Gemstone.GemAssetItemRow
import struct Gemstone.GemAutocloseSession
import struct Gemstone.GemInfoSheet
import struct Gemstone.GemPickerOption
import InfoSheet
import Primitives
import PrimitivesComponents

public enum AmountSheetType: Identifiable {
    case infoAction(GemInfoSheet)
    case fiatConnect(assetAddress: AssetAddress, wallet: Wallet)
    case leverageSelector(selection: SelectionState<GemPickerOption>)
    case autoclose(session: GemAutocloseSession, row: GemAssetItemRow)

    public var id: String {
        switch self {
        case let .infoAction(sheet): "info-action-\(sheet.hashValue)"
        case .fiatConnect: "fiat-connect"
        case .leverageSelector: "leverage-selector"
        case .autoclose: "autoclose"
        }
    }
}
