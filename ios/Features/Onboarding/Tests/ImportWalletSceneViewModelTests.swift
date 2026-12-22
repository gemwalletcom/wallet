// Copyright (c). Gem Wallet. All rights reserved.

import class Gemstone.GemWalletService
import class Gemstone.GemWalletSessionService
import GemstonePrimitives
import GemstonePrimitivesTestKit
import GemstoneServices
import GemstoneServicesTestKit
import InfoSheet
@testable import Onboarding
@testable import OnboardingTestKit
import Primitives
import PrimitivesTestKit
import Store
import StoreTestKit
import Testing

@MainActor
struct ImportWalletSceneViewModelTests {
    @Test
    func importActivatesANewWallet() async throws {
        let db = DB.mock(chains: [.ethereum])
        let sessionStore = GemstoneWalletSessionStore.mock()
        let session = GemWalletSessionService.mock(store: WalletStore.mock(db: db), sessionStore: sessionStore)
        let service = GemWalletService.mock(db: db, sessionStore: sessionStore)
        var completed = false
        let model = ImportWalletSceneViewModel.mock(service: service, onComplete: { completed = true })
        model.inputModel.text = LocalKeystore.words.joined(separator: " ")

        await model.onSelectActionButton()

        #expect(model.isPresentingExistingWallet == nil)
        #expect(try await session.getCurrentWalletId() == service.wallets().first?.id, "an import needs no second call to become current")
        #expect(completed)
    }

    @Test
    func anExistingWalletOpensOnlyWhenTheUserContinues() async throws {
        let db = DB.mock(chains: [.ethereum])
        let sessionStore = GemstoneWalletSessionStore.mock()
        let session = GemWalletSessionService.mock(store: WalletStore.mock(db: db), sessionStore: sessionStore)
        let service = GemWalletService.mock(db: db, sessionStore: sessionStore)
        let phrase = LocalKeystore.words.joined(separator: " ")
        let existing = try await service.importWallet(kind: .phrase, chain: .ethereum, input: phrase, nameRecord: .none, source: .import).wallet().toPrimitives()
        let current = try await service.importWallet(kind: .phrase, chain: .ethereum, input: service.createWallet().joined(separator: " "), nameRecord: .none, source: .import).wallet().toPrimitives()
        var completed = false
        let model = ImportWalletSceneViewModel.mock(service: service, onComplete: { completed = true })
        model.inputModel.text = phrase

        await model.onSelectActionButton()

        #expect(model.isPresentingExistingWallet != nil)
        #expect(try session.getCurrentWalletId() == current.id, "closing the sheet leaves the current wallet as it was")
        #expect(completed == false)

        guard case let .action(_, onContinue) = try #require(model.isPresentingExistingWallet?.button) else {
            Issue.record("the sheet offers Continue")
            return
        }
        onContinue()

        #expect(model.isPresentingExistingWallet == nil)
        #expect(try session.getCurrentWalletId() == existing.id)
        #expect(completed)
    }

    @Test
    @available(iOS 26.0, *)
    func theWordsTheImportRefusesAreHighlightedUntilTheInputChanges() async {
        let model = ImportWalletSceneViewModel.mock()
        let editor = PhraseTextEditorViewModel(placeholder: "", input: model.inputModel)
        let highlighted = { editor.content.runs.filter { $0.foregroundColor != nil }.map { String(editor.content[$0.range].characters) } }
        model.inputModel.text = "Maestro abandon maestro"
        editor.onChangeText()

        await model.onSelectActionButton()
        editor.onChangeInvalidWords()
        #expect(highlighted() == ["Maestro", "maestro"])

        model.inputModel.text = "Maestro abandon"
        editor.onChangeText()
        #expect(highlighted().isEmpty)
    }

    @Test
    func resolvesNameOnlyForAddressImport() {
        let model = ImportWalletSceneViewModel.mock()

        model.importType = .privateKey
        model.onChangeInput("", newValue: "vitalik.eth")

        #expect(model.nameRecordViewModel.state.indicator() != .loading)

        model.importType = .address
        model.onChangeInput("", newValue: "vitalik.eth")

        #expect(model.nameRecordViewModel.state.indicator() == .loading)
    }

    @Test
    func aSuggestionCompletesTheLastWord() {
        let model = ImportWalletSceneViewModel.mock()

        model.inputModel.text = "abandon woo"

        #expect(model.wordsSuggestion == ["wood", "wool"])

        model.onSelectWord("wood")

        #expect(model.inputModel.text == "abandon wood ")
        #expect(model.inputModel.cursor == 13)
        #expect(model.wordsSuggestion.isEmpty)
    }

    @Test
    func aCursorInsideThePhraseHidesSuggestions() {
        let model = ImportWalletSceneViewModel.mock()
        model.inputModel.text = "abandon woo"

        model.inputModel.cursor = 3

        #expect(model.wordsSuggestion.isEmpty)

        model.inputModel.cursor = 11

        #expect(model.wordsSuggestion == ["wood", "wool"])
    }
}
