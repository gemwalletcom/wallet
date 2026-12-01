// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemFormattedNumber
import GemstonePrimitives
import Localization
import Style
import SwiftUI

struct FearGreedView: View {
    private let title: String
    private let index: GemFormattedNumber
    private let progress: Double

    init(title: String, index: GemFormattedNumber, progress: Double) {
        self.title = title
        self.index = index
        self.progress = progress
    }

    var body: some View {
        ExploreCardView {
            Text(title)
                .textStyle(.footnote)
                .lineLimit(1)
            FearGreedGaugeView(index: index.text(), progress: progress)
                .frame(maxWidth: .infinity)
        }
    }
}

#Preview {
    FearGreedView(
        title: Localized.Markets.fearGreed,
        index: GemFormattedNumber(value: 64, unit: .plain, display: .number(precision: .fraction(min: 0, max: 0)), notation: .plain, tone: .plain, rounding: .toNearest, exact: nil),
        progress: 0.64,
    )
    .frame(width: 120)
    .fixedSize(horizontal: false, vertical: true)
    .padding(.medium)
    .background(Colors.insetGroupedListStyle)
}
