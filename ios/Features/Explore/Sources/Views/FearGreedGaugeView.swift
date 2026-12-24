// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.GemValueTone
import PrimitivesComponents
import Style
import SwiftUI

struct FearGreedGaugeView: View {
    private let index: String
    private let tone: GemValueTone
    private let progress: Double

    private let lineWidth: CGFloat = .space6

    init(index: String, tone: GemValueTone, progress: Double) {
        self.index = index
        self.tone = tone
        self.progress = progress
    }

    var body: some View {
        GeometryReader { geometry in
            let inset = lineWidth / 2
            let center = CGPoint(x: geometry.size.width / 2, y: geometry.size.height - inset)
            let radius = min(geometry.size.width / 2 - inset, geometry.size.height - 2 * inset)
            ZStack {
                arc(center: center, radius: radius, progress: 1, color: Colors.gray.opacity(.light))
                arc(center: center, radius: radius, progress: progress, color: tone.color)

                Text(index)
                    .textStyle(.bodySemibold)
                    .position(x: center.x, y: center.y - radius / 3)
            }
        }
        .aspectRatio(2, contentMode: .fit)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(index)
    }

    private func arc(center: CGPoint, radius: CGFloat, progress: Double, color: Color) -> some View {
        Path { path in
            path.addArc(center: center, radius: radius, startAngle: .degrees(180), endAngle: .degrees(180 + 180 * progress), clockwise: false)
        }
        .stroke(color, style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))
    }
}

#Preview {
    VStack(spacing: .medium) {
        FearGreedGaugeView(index: "12", tone: .negative, progress: 0.12)
        FearGreedGaugeView(index: "50", tone: .warning, progress: 0.5)
        FearGreedGaugeView(index: "100", tone: .positive, progress: 1)
    }
    .frame(width: 100)
    .padding(.medium)
}
