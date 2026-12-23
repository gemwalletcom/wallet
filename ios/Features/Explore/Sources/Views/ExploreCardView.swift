// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

struct ExploreCardView<Content: View>: View {
    private let content: Content

    init(@ViewBuilder content: () -> Content) {
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: .tiny) {
            content
        }
        .lineLimit(1)
        .minimumScaleFactor(0.6)
        .padding(.space12)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(Colors.listStyleColor)
        .clipShape(RoundedRectangle(cornerRadius: .space12))
    }
}
