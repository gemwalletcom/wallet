// Copyright (c). Gem Wallet. All rights reserved.

import Components
import SwiftUI

public struct WheelPickerSheet<T: WheelPickerDisplayable>: View {
    private let title: String
    private let options: [T]
    private let onConfirm: (T) -> Void

    @Environment(\.dismiss) private var dismiss
    @State private var selection: T

    public init(title: String, options: [T], selection: T, onConfirm: @escaping (T) -> Void) {
        self.title = title
        self.options = options
        self.onConfirm = onConfirm
        _selection = State(initialValue: selection)
    }

    public var body: some View {
        NavigationStack {
            WheelPickerView(options: options, selection: $selection)
                .navigationBarTitleDisplayMode(.inline)
                .navigationTitle(title)
                .toolbar {
                    ToolbarDismissItem()
                    ToolbarConfirmItem {
                        onConfirm(selection)
                        dismiss()
                    }
                }
        }
        .presentationDetents([.height(300)])
    }
}
