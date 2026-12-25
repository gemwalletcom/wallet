// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public struct ToolbarDismissItem: ToolbarContent {
    @Environment(\.dismiss) private var dismiss

    private let action: (() -> Void)?

    public init(action: (() -> Void)? = nil) {
        self.action = action
    }

    public var body: some ToolbarContent {
        ToolbarItem(placement: .topBarLeading) {
            Button("", systemImage: SystemImage.xmark, action: action ?? { dismiss() })
        }
    }
}

public extension View {
    func toolbarDismissItem() -> some View {
        toolbar { ToolbarDismissItem() }
    }
}
