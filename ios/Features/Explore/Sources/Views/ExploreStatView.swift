// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemExploreStat
import struct Gemstone.GemFormattedNumber
import GemstonePrimitives
import PrimitivesComponents
import Style
import SwiftUI

struct ExploreStatView: View {
    private let stat: GemExploreStat

    init(stat: GemExploreStat) {
        self.stat = stat
    }

    var body: some View {
        ExploreCardView {
            Text(stat.metric.title)
                .textStyle(.footnote)
            switch stat.content {
            case let .value(value, change):
                valueView(value: value, change: change)
            case let .gauge(index, progress):
                FearGreedGaugeView(index: index.text(), progress: progress)
            }
        }
    }

    private func valueView(value: GemFormattedNumber, change: GemFormattedNumber) -> some View {
        VStack(alignment: .leading, spacing: .tiny) {
            Text(value.text())
                .textStyle(.bodySemibold)
            Text([change.tone.directionGlyph, change.text()].compactMap(\.self).joined(separator: " "))
                .textStyle(TextStyle(font: .footnote, color: change.tone.color))
        }
    }
}
