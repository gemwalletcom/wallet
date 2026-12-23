// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public struct ToolbarSearchItem: ToolbarContent {
    private let action: () -> Void

    public init(action: @escaping () -> Void) {
        self.action = action
    }

    public var body: some ToolbarContent {
        ToolbarItem(placement: .topBarTrailing) {
            Button(action: action) {
                Images.System.search
            }
            .accessibilityIdentifier("search")
        }
    }
}
