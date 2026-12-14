// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemCopy
import struct Gemstone.GemSecretPhrasePage
import struct Gemstone.GemSecretScreen
import enum Gemstone.GemWalletSecret
import func Gemstone.privateKeyCopy
import func Gemstone.secretPhraseCopy
import func Gemstone.secretPhrasePages
import func Gemstone.secretScreen
import GemstonePrimitives
import Localization
import Primitives
import Style
import SwiftUI

public struct ShowSecretDataScene: View {
    private let secret: GemWalletSecret
    private let continueAction: VoidAction
    private let phrasePages: [GemSecretPhrasePage]
    @State private var phrasePage = 0
    @State private var isPresentingCopyToast: GemCopy?

    public init(secret: GemWalletSecret, continueAction: VoidAction = nil) {
        self.secret = secret
        self.continueAction = continueAction
        phrasePages = switch secret {
        case let .words(words): secretPhrasePages(wordCount: words.count)
        case .privateKey: []
        }
    }

    public var body: some View {
        let screen = screen
        List {
            Section {
                CalloutView(style: screen.warning.calloutViewStyle)
            }
            .cleanListRow()

            Section {
                SecretDataTypeView(secret: secret, phrasePages: phrasePages, phrasePage: $phrasePage)
            }
            .cleanListRow()

            if let scope {
                Text(scope)
                    .textStyle(.calloutSecondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: .infinity)
                    .accessibilityIdentifier("private_key_scope")
                    .cleanListRow()
            }

            if continueAction == nil {
                copyButton
                    .frame(maxWidth: .infinity, alignment: .center)
                    .cleanListRow()
            }
        }
        .safeAreaButton(isVisible: continueAction != nil) {
            copyButton
        } button: {
            StateButton(
                text: hasNextPhrasePage ? Localized.Common.next : Localized.Common.continue,
                action: onContinue,
            )
        }
        .contentMargins([.top], .extraSmall, for: .scrollContent)
        .listSectionSpacing(.custom(.medium))
        .toolbarInfoButton(url: docsUrl)
        .navigationTitle(screen.title.text)
        .copyToast($isPresentingCopyToast)
        .detectScreenshots(kind: secret.kind)
        .protectFromScreenRecording()
    }

    private var copyButton: some View {
        ListButton(
            title: Localized.Common.copy,
            image: Images.System.copy,
            action: copy,
        )
    }

    private var screen: GemSecretScreen {
        secretScreen(kind: secret.kind, isNew: continueAction != nil)
    }

    private var scope: String? {
        switch secret {
        case .words: nil
        case let .privateKey(_, scope): scope.description
        }
    }

    private var secretCopy: GemCopy {
        switch secret {
        case let .words(words): secretPhraseCopy(words: words)
        case let .privateKey(key, _): privateKeyCopy(key: key)
        }
    }

    private var docsUrl: URL {
        secret.kind.securityDocsUrl
    }

    private func copy() {
        isPresentingCopyToast = secretCopy
    }

    private var hasNextPhrasePage: Bool {
        phrasePage + 1 < phrasePages.count
    }

    private func onContinue() {
        guard hasNextPhrasePage else {
            continueAction?()
            return
        }
        withAnimation {
            phrasePage += 1
        }
    }
}
