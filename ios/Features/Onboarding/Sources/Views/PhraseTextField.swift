// Copyright (c). Gem Wallet. All rights reserved.

import SwiftUI

@available(iOS 18.0, *)
struct PhraseTextField: View {
    let title: String
    @Binding var model: ImportInputViewModel

    @State private var selection: Range<Int>?

    var body: some View {
        TextField(title, text: $model.text, selection: textSelection, axis: .vertical)
            .writingToolsBehavior(.disabled)
            .onChange(of: selection) { _, selection in
                guard let cursor = selection?.lowerBound, cursor != model.cursor else { return }
                model.cursor = cursor
            }
            .onChange(of: model.cursor) { _, cursor in
                guard let cursor, cursor != selection?.lowerBound else { return }
                selection = cursor ..< cursor
            }
    }

    private var textSelection: Binding<TextSelection?> {
        Binding(
            get: { selection.map { TextSelection(range: index(at: $0.lowerBound) ..< index(at: $0.upperBound)) } },
            set: { selection = offsets(of: $0) },
        )
    }

    private func index(at offset: Int) -> String.Index {
        String.Index(utf16Offset: min(offset, model.text.utf16.count), in: model.text)
    }

    private func offsets(of selection: TextSelection?) -> Range<Int>? {
        guard case let .selection(range) = selection?.indices, range.upperBound <= model.text.endIndex else { return nil }
        return range.lowerBound.utf16Offset(in: model.text) ..< range.upperBound.utf16Offset(in: model.text)
    }
}
