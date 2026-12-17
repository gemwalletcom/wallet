// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public struct RemoveButton: View {
    private let action: () -> Void

    public init(action: @escaping () -> Void) {
        self.action = action
    }

    public var body: some View {
        Button(action: action) {
            Images.System.xmark
                .resizable()
                .fontWeight(.semibold)
                .frame(size: .space12)
                .foregroundStyle(Colors.black)
                .padding(.small)
                .liquidGlass(in: Circle()) { view in
                    view
                        .background(Colors.listStyleColor)
                        .clipShape(Circle())
                }
                .padding(.small)
                .contentShape(Circle())
        }
        .buttonStyle(.borderless)
    }
}
