// Copyright (c). Gem Wallet. All rights reserved.

import struct Gemstone.GemSecretPhrasePage
import enum Gemstone.GemWalletSecret
import Primitives
import Style
import SwiftUI

struct SecretDataTypeView: View {
    private let secret: GemWalletSecret
    private let phrasePages: [GemSecretPhrasePage]
    @Binding private var phrasePage: Int

    init(secret: GemWalletSecret, phrasePages: [GemSecretPhrasePage], phrasePage: Binding<Int>) {
        self.secret = secret
        self.phrasePages = phrasePages
        _phrasePage = phrasePage
    }

    var body: some View {
        switch secret {
        case let .words(words):
            SecretPhrasePagesView(words: words, pages: phrasePages, page: $phrasePage)
        case let .privateKey(key, _):
            CaptureProtectedView {
                Text(key.preventingHyphenation)
                    .multilineTextAlignment(.center)
                    .padding(.horizontal, .medium)
                    .frame(maxWidth: .scene.content.maxWidth)
            }
        }
    }
}
