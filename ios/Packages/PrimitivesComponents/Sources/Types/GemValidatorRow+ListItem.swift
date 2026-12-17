// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemValidatorRow
import Primitives

public extension GemValidatorRow {
    var listItem: ListItemModel {
        ListItemModel(title: name, subtitle: apr.text)
    }

    var assetImage: AssetImage {
        AssetImage(type: .text(placeholder), imageURL: imageUrl.asURL)
    }
}
