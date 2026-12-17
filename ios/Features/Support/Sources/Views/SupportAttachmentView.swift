// Copyright (c). Gem Wallet. All rights reserved.

import Components
import enum Gemstone.GemSupportAttachmentRow
import PrimitivesComponents
import Style
import SwiftUI

struct SupportAttachmentView: View {
    private static let cornerRadius: CGFloat = .space16
    private static let cornerInset = cornerRadius * (1 - 1 / 2.squareRoot())

    let row: GemSupportAttachmentRow
    let onRemove: () -> Void

    var body: some View {
        Group {
            switch row {
            case let .transaction(row): TransactionView(row: row)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, .space12)
        .padding(.vertical, .small)
        .background(Colors.white)
        .clipShape(RoundedRectangle(cornerRadius: Self.cornerRadius))
        .overlay(alignment: .topTrailing) {
            RemoveButton(action: onRemove)
                .alignmentGuide(.top) { $0[VerticalAlignment.center] }
                .alignmentGuide(.trailing) { $0[HorizontalAlignment.center] }
                .offset(x: -Self.cornerInset, y: Self.cornerInset)
        }
        .padding(.horizontal, .medium)
        .padding(.top, .medium)
    }
}
