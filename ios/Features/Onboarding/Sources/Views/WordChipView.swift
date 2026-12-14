// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

struct WordChipView: View {
    private static let shakeOffsets: [CGFloat] = [6, 3].flatMap { [$0, -$0] } + [0]

    let word: String
    let onPick: () -> Bool

    @State private var rejections = 0

    var body: some View {
        KeyframeAnimator(initialValue: CGFloat.zero, trigger: rejections) { offset in
            Button {
                if !onPick() {
                    rejections += 1
                }
            } label: {
                Text(word)
                    .lineLimit(1)
                    .minimumScaleFactor(0.8)
                    .frame(maxWidth: .infinity)
            }
            .buttonStyle(.styled(palette(offset: offset), paddingHorizontal: .small, paddingVertical: .tiny, glassEffect: .disabled))
            .offset(x: offset)
            .accessibilityIdentifier("word_option")
        } keyframes: { _ in
            KeyframeTrack {
                for offset in Self.shakeOffsets {
                    CubicKeyframe(offset, duration: 0.07)
                }
            }
        }
        .sensoryFeedback(.error, trigger: rejections)
    }

    private func palette(offset: CGFloat) -> ButtonStylePalette {
        offset == 0 ? .blueGrayPressed : .red
    }
}
