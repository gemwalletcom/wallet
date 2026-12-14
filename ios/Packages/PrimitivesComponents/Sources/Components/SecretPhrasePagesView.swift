// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemSecretPhrasePage
import Localization
import Style
import SwiftUI

struct SecretPhrasePagesView: View {
    private let words: [String]
    private let pages: [GemSecretPhrasePage]
    @Binding private var page: Int

    init(words: [String], pages: [GemSecretPhrasePage], page: Binding<Int>) {
        self.words = words
        self.pages = pages
        _page = page
    }

    var body: some View {
        VStack(spacing: .medium) {
            ScrollView(.horizontal) {
                HStack(alignment: .top, spacing: .zero) {
                    ForEach(pages.indices, id: \.self) { index in
                        CaptureProtectedView {
                            SecretPhraseGridView(words: words, rows: pages[index].rows)
                        }
                        .containerRelativeFrame(.horizontal)
                    }
                }
                .scrollTargetLayout()
            }
            .scrollTargetBehavior(.paging)
            .scrollPosition(id: scrolledPage)
            .scrollIndicators(.hidden)
            .scrollBounceBehavior(.basedOnSize, axes: .horizontal)

            if pages.count > 1, pages.indices.contains(page) {
                VStack(spacing: .tiny) {
                    PageControl(numberOfPages: pages.count, currentPage: $page)
                    Text(Localized.SecretPhrase.wordsShown(pages[page].wordsShown, words.count))
                        .textStyle(.calloutSecondary)
                        .accessibilityIdentifier("phrase_words_shown")
                }
            }
        }
    }

    private var scrolledPage: Binding<Int?> {
        Binding(
            get: { page },
            set: { page = $0 ?? page },
        )
    }
}
