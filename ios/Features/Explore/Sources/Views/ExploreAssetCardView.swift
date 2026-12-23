// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemAssetItemRow
import PrimitivesComponents
import Style
import SwiftUI

struct ExploreAssetCardView: View {
    private let row: GemAssetItemRow

    init(row: GemAssetItemRow) {
        self.row = row
    }

    var body: some View {
        ExploreCardView {
            HStack(spacing: .space6) {
                AssetImageView(assetImage: AssetImage(icon: row.icon), size: .image.semiMedium)
                AssetItemTextView(row: row)
            }
        }
    }
}
