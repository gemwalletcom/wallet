// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemAssetItemRow
import GemstonePrimitives
import Style
import SwiftUI

public struct AssetItemTextView: View {
    private let row: GemAssetItemRow

    public init(row: GemAssetItemRow) {
        self.row = row
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: .tiny) {
            HStack(spacing: .tiny) {
                Text(row.title)
                    .textStyle(.bodySemibold)
                    .lineLimit(1)
                if let titleExtra = row.titleExtra {
                    Text(titleExtra)
                        .textStyle(.calloutSecondary)
                }
            }
            subtitleView
        }
    }

    @ViewBuilder
    private var subtitleView: some View {
        let texts = [row.subtitle, row.subtitleExtra].compactMap(\.self)
        if texts.isNotEmpty {
            HStack(spacing: .extraSmall) {
                ForEach(Array(texts.enumerated()), id: \.offset) { _, text in
                    Text(text.text.text)
                        .textStyle(TextStyle(font: .footnote, color: text.tone.color))
                }
            }
            .numericTransition(for: texts.map(\.text.text))
        }
    }
}
