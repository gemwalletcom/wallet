// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

struct FearGreedGaugeView: View {
    private let index: String
    private let progress: Double

    private let lineWidth: CGFloat = .space6
    private let knobSize: CGFloat = .space12

    init(index: String, progress: Double) {
        self.index = index
        self.progress = progress
    }

    var body: some View {
        GeometryReader { geometry in
            let inset = knobSize / 2
            let center = CGPoint(x: geometry.size.width / 2, y: geometry.size.height - inset)
            let radius = min(geometry.size.width / 2 - inset, geometry.size.height - 2 * inset)
            let angle = Angle.degrees(180 + 180 * progress)
            ZStack {
                Path { path in
                    path.addArc(center: center, radius: radius, startAngle: .degrees(180), endAngle: .degrees(360), clockwise: false)
                }
                .stroke(gradient, style: StrokeStyle(lineWidth: lineWidth, lineCap: .round))

                Circle()
                    .fill(Colors.whiteSolid)
                    .overlay(Circle().stroke(Colors.blackSolid.opacity(.light), lineWidth: .space1))
                    .frame(width: knobSize, height: knobSize)
                    .position(
                        x: center.x + radius * cos(angle.radians),
                        y: center.y + radius * sin(angle.radians),
                    )

                Text(index)
                    .textStyle(TextStyle(font: .headline, color: Colors.black, fontWeight: .bold))
                    .position(x: center.x, y: center.y - radius / 3)
            }
        }
        .aspectRatio(2, contentMode: .fit)
        .accessibilityElement(children: .ignore)
        .accessibilityLabel(index)
    }

    private var gradient: LinearGradient {
        LinearGradient(
            colors: [Colors.red, Colors.orange, Color.yellow, Colors.green],
            startPoint: .leading,
            endPoint: .trailing,
        )
    }
}

#Preview {
    VStack(spacing: .medium) {
        FearGreedGaugeView(index: "12", progress: 0.12)
        FearGreedGaugeView(index: "64", progress: 0.64)
        FearGreedGaugeView(index: "100", progress: 1)
    }
    .frame(width: 100)
    .padding(.medium)
}
