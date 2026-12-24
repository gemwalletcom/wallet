// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public struct ToolbarConfirmItem: ToolbarContent {
    private let isEnabled: Bool
    private let isLoading: Bool
    private let identifier: String
    private let action: () -> Void

    public init(
        isEnabled: Bool = true,
        isLoading: Bool = false,
        identifier: String = "confirm_action",
        action: @escaping () -> Void,
    ) {
        self.isEnabled = isEnabled
        self.isLoading = isLoading
        self.identifier = identifier
        self.action = action
    }

    public var body: some ToolbarContent {
        ToolbarItem(placement: .topBarTrailing) {
            if isLoading {
                ProgressView()
            } else {
                Button("", systemImage: SystemImage.checkmark, action: action)
                    .disabled(!isEnabled)
                    .accessibilityIdentifier(identifier)
            }
        }
    }
}
