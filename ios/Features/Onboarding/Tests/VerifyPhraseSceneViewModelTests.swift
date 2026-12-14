// Copyright (c). Gem Wallet. All rights reserved.

import enum Gemstone.GemServiceError
import struct Gemstone.GemVerifyPhraseSession
import struct Gemstone.GemVerifyPhraseSetup
@testable import Onboarding
import Primitives
import Testing

@MainActor
struct VerifyPhraseSceneViewModelTests {
    private let words = ["alpha", "beta", "gamma", "delta", "echo", "fox", "golf", "hotel"]
    private let chips = ["gamma", "alpha", "delta", "beta", "hotel", "golf", "fox", "echo"]

    private func setup(verifiedCount: Int = 0) -> GemVerifyPhraseSetup {
        GemVerifyPhraseSetup(
            choices: chips,
            session: GemVerifyPhraseSession(expected: Array(0 ..< 8), chips: [2, 0, 3, 1, 7, 6, 5, 4], places: [1, 6], verifiedCount: verifiedCount, isCreating: false),
        )
    }

    @Test
    func failedCreationReEnablesTheButtonAndShowsTheError() async {
        let model = VerifyPhraseSceneViewModel(words: words, setup: setup(verifiedCount: 2)) { _ in throw AnyError("keystore write failed") }
        model.onContinue()

        await model.complete()

        #expect(model.buttonState == .normal)
        #expect(model.isPresentingAlertMessage?.message == AnyError("keystore write failed").localizedDescription)
    }

    @Test
    func cancelledPromptReEnablesTheButtonWithoutAnError() async {
        let model = VerifyPhraseSceneViewModel(words: words, setup: setup(verifiedCount: 2)) { _ in throw GemServiceError.Cancelled }
        model.onContinue()

        await model.complete()

        #expect(model.buttonState == .normal)
        #expect(model.isPresentingAlertMessage == nil)
    }

    @Test
    func successfulCreationKeepsTheButtonBusyWhileTheFlowMovesOn() async {
        let model = VerifyPhraseSceneViewModel(words: words, setup: setup(verifiedCount: 2)) { _ in }
        model.onContinue()

        await model.complete()

        #expect(model.buttonState == .loading(showProgress: true))
        #expect(model.isPresentingAlertMessage == nil)
    }

    @Test
    func pickingTheAskedWordsEnablesTheButton() {
        let model = VerifyPhraseSceneViewModel(words: words, setup: setup()) { _ in }

        #expect(model.rows == [.pair(left: 1, right: 6)])
        #expect(model.wordsIndex == 1)
        #expect(model.choices.map(\.word) == ["gamma", "alpha", "delta", "beta"])
        #expect(model.verifiedWords == Array(repeating: "", count: 8))

        #expect(model.pickWord(index: model.choices[3]))
        #expect(model.wordsIndex == 6)
        #expect(model.choices.map(\.word) == ["hotel", "golf", "fox", "echo"])
        #expect(model.verifiedWords == ["", "beta", "", "", "", "", "", ""])
        #expect(model.buttonState == .disabled)

        #expect(model.pickWord(index: model.choices[1]))
        #expect(model.wordsIndex == nil)
        #expect(model.choices.isEmpty)
        #expect(model.verifiedWords == ["", "beta", "", "", "", "", "golf", ""])
        #expect(model.buttonState == .normal)
    }

    @Test
    func aWrongWordLeavesTheButtonDisabled() {
        let model = VerifyPhraseSceneViewModel(words: words, setup: setup()) { _ in }

        #expect(model.pickWord(index: model.choices[1]) == false)
        #expect(model.buttonState == .disabled)
        #expect(model.verifiedWords == Array(repeating: "", count: 8))
        #expect(model.wordsIndex == 1)
    }
}
