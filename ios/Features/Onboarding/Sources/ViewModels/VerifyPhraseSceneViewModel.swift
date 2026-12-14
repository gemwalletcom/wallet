// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Foundation
import enum Gemstone.GemSecretPhraseRow
import struct Gemstone.GemVerifyPhraseSession
import struct Gemstone.GemVerifyPhraseSetup
import struct Gemstone.GemVerifyPhraseViewState
import GemstonePrimitives
import Localization
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

@Observable
@MainActor
final class VerifyPhraseSceneViewModel {
    private let onComplete: ([String]) async throws -> Void
    private let words: [String]
    private let chips: [String]

    private var session: GemVerifyPhraseSession {
        didSet { viewState = session.viewState() }
    }

    private var viewState: GemVerifyPhraseViewState
    var isPresentingAlertMessage: AlertMessage?

    init(
        words: [String],
        setup: GemVerifyPhraseSetup,
        onComplete: @escaping ([String]) async throws -> Void,
    ) {
        self.words = words
        chips = setup.choices
        session = setup.session
        viewState = setup.session.viewState()
        self.onComplete = onComplete
    }

    var wordsIndex: Int? {
        viewState.nextIndex
    }

    var title: String {
        Localized.VerifyPhrase.title
    }

    var rows: [GemSecretPhraseRow] {
        viewState.rows
    }

    var verifiedWords: [String] {
        words.enumerated().map { viewState.verified.contains($0.offset) ? $0.element : .empty }
    }

    var choices: [WordIndex] {
        viewState.choices.map { WordIndex(index: $0, word: chips[$0]) }
    }

    var buttonState: ButtonState {
        viewState.button.state
    }

    func pickWord(index: WordIndex) -> Bool {
        let picked = session.onPick(choice: index.index)
        guard picked != session else { return false }
        session = picked
        return true
    }
}

// MARK: - Actions

extension VerifyPhraseSceneViewModel {
    func onContinue() {
        session = session.onCreating(isCreating: true)
        Task {
            await complete()
        }
    }

    func complete() async {
        do {
            try await onComplete(words)
        } catch {
            session = session.onCreating(isCreating: false)
            isPresentingAlertMessage = AlertMessage(title: Localized.Errors.createWallet(""), error: error)
        }
    }
}
