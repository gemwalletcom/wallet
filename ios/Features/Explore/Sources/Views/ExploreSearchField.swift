// Copyright (c). Gem Wallet. All rights reserved.

import Localization
import Style
import SwiftUI

struct ExploreSearchField: View {
    private let placeholder: String
    private let action: () -> Void

    init(placeholder: String, action: @escaping () -> Void) {
        self.placeholder = placeholder
        self.action = action
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: .small) {
                Images.System.search
                Text(placeholder)
                    .lineLimit(1)
                Spacer()
            }
            .textStyle(.bodySecondary)
            .padding(.horizontal, .medium)
            .padding(.vertical, .space12)
            .background(Colors.listStyleColor)
            .clipShape(Capsule())
            .contentShape(Capsule())
        }
        .buttonStyle(.plain)
    }
}

#Preview {
    ExploreSearchField(placeholder: Localized.Explore.searchPlaceholder, action: {})
        .padding(.medium)
        .background(Colors.insetGroupedListStyle)
}
