// Copyright (c). Gem Wallet. All rights reserved.

import func Gemstone.formattedCurrency
import struct Gemstone.GemFormattedNumber
import GemstonePrimitives
import Localization
import PrimitivesComponents
import Style
import SwiftUI

struct ExploreStatView: View {
    private let title: String
    private let value: GemFormattedNumber
    private let change: GemFormattedNumber

    init(title: String, value: GemFormattedNumber, change: GemFormattedNumber) {
        self.title = title
        self.value = value
        self.change = change
    }

    var body: some View {
        ExploreCardView {
            Text(title)
                .textStyle(.footnote)
                .lineLimit(1)
            VStack(alignment: .leading, spacing: .tiny) {
                Text(value.text())
                    .textStyle(TextStyle(font: .headline, color: Colors.black, fontWeight: .bold))
                Text(changeText)
                    .textStyle(TextStyle(font: .footnote, color: change.tone.color, fontWeight: .semibold))
            }
            .lineLimit(1)
        }
    }

    private var changeText: String {
        [change.tone.directionGlyph, change.text()]
            .compactMap(\.self)
            .joined(separator: " ")
    }
}

#Preview {
    HStack(spacing: .small) {
        ExploreStatView(
            title: Localized.Asset.marketCap,
            value: formattedCurrency(value: 3_120_000_000_000, code: "USD", style: .abbreviated),
            change: GemFormattedNumber(value: 1.24, unit: .percent, display: .number(precision: .fraction(min: 2, max: 2)), notation: .plain, tone: .positive, rounding: .toNearest, exact: nil),
        )
        ExploreStatView(
            title: Localized.Markets.dailyVolume,
            value: formattedCurrency(value: 118_400_000_000, code: "USD", style: .abbreviated),
            change: GemFormattedNumber(value: 3.8, unit: .percent, display: .number(precision: .fraction(min: 2, max: 2)), notation: .plain, tone: .negative, rounding: .toNearest, exact: nil),
        )
    }
    .fixedSize(horizontal: false, vertical: true)
    .padding(.medium)
    .background(Colors.insetGroupedListStyle)
}
