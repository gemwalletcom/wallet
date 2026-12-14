// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.GemSecretPhraseRow
import Style
import SwiftUI

public struct SecretPhraseGridView: View {
    private let words: [String]
    private let rows: [GemSecretPhraseRow]
    private let highlightIndex: Int?

    public init(
        words: [String],
        rows: [GemSecretPhraseRow],
        highlightIndex: Int? = .none,
    ) {
        self.words = words
        self.rows = rows
        self.highlightIndex = highlightIndex
    }

    public var body: some View {
        VStack(spacing: .small) {
            ForEach(rows, id: \.self) { row in
                Group {
                    switch row {
                    case let .pair(left, right):
                        HStack(spacing: .small) {
                            cell(for: left)
                            cell(for: right)
                        }
                    case let .single(index):
                        HStack {
                            Spacer()
                            cell(for: index)
                                .fixedSize(horizontal: true, vertical: false)
                            Spacer()
                        }
                    }
                }
                .padding(.vertical, .space2)
            }
        }
        .padding(.horizontal, .medium)
        .frame(maxWidth: .scene.content.maxWidth)
    }

    private func cell(for index: Int) -> some View {
        HStack {
            Text("\(index + 1).")
                .fontWeight(.semibold)
                .foregroundStyle(Colors.grayLight)
                .multilineTextAlignment(.leading)
                .padding(.leading, .small)
                .accessibilityIdentifier("word_number_\(index)")
            Text(words[index])
                .fontWeight(.semibold)
                .foregroundStyle(Colors.black)
                .allowsTightening(false)
                .multilineTextAlignment(.leading)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityIdentifier("word_\(index)")
            Spacer()
        }
        .padding(.small)
        .background(Colors.listStyleColor)
        .cornerRadius(.space10)
        .overlay {
            if highlightIndex == index {
                RoundedRectangle(cornerRadius: .space10)
                    .stroke(Colors.blue, lineWidth: 2)
            }
        }
    }
}
