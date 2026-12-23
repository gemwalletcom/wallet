// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemAssetIcon
import struct Gemstone.GemAssetItemRow
import struct Gemstone.GemFormattedNumber
import struct Gemstone.GemRowText
import Primitives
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
                VStack(alignment: .leading, spacing: .extraSmall) {
                    Text(row.title)
                        .textStyle(TextStyle(font: .body, color: Colors.black, fontWeight: .semibold))
                    if let subtitle = row.subtitle {
                        Text(subtitle.text.text)
                            .textStyle(TextStyle(font: .footnote, color: subtitle.tone.color, fontWeight: .semibold))
                    }
                }
                .lineLimit(1)
                .minimumScaleFactor(0.6)
            }
        }
    }
}

#Preview {
    HStack(spacing: .small) {
        ExploreAssetCardView(
            row: GemAssetItemRow(
                icon: GemAssetIcon(image: .local(chain: Chain.zcash.rawValue), badge: nil, placeholder: "Z"),
                title: "ZEC",
                titleExtra: nil,
                subtitle: GemRowText(
                    text: .number(number: GemFormattedNumber(value: 18.42, unit: .percent, display: .number(precision: .fraction(min: 2, max: 2)), notation: .signed, tone: .positive, rounding: .toNearest, exact: nil)),
                    tone: .positive,
                ),
                subtitleExtra: nil,
                trailing: .none,
                masksBalance: false,
            ),
        )
        ExploreAssetCardView(
            row: GemAssetItemRow(
                icon: GemAssetIcon(image: .local(chain: Chain.solana.rawValue), badge: nil, placeholder: "S"),
                title: "SOL",
                titleExtra: nil,
                subtitle: GemRowText(
                    text: .number(number: GemFormattedNumber(value: -2.32, unit: .percent, display: .number(precision: .fraction(min: 2, max: 2)), notation: .signed, tone: .negative, rounding: .toNearest, exact: nil)),
                    tone: .negative,
                ),
                subtitleExtra: nil,
                trailing: .none,
                masksBalance: false,
            ),
        )
    }
    .fixedSize(horizontal: false, vertical: true)
    .padding(.medium)
    .background(Colors.insetGroupedListStyle)
}
