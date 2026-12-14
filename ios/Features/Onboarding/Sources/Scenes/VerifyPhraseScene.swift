// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Localization
import PrimitivesComponents
import Style
import SwiftUI

struct VerifyPhraseScene: View {
    private static let choiceColumns = Array(repeating: GridItem(.flexible(), spacing: .small), count: 3)

    @State private var model: VerifyPhraseSceneViewModel

    init(model: VerifyPhraseSceneViewModel) {
        _model = State(initialValue: model)
    }

    var body: some View {
        List {
            CalloutView(style: .header(title: Localized.SecretPhrase.Confirm.QuickTest.title))
                .cleanListRow()

            Section {
                CaptureProtectedView {
                    SecretPhraseGridView(
                        words: model.verifiedWords,
                        rows: model.rows,
                        highlightIndex: model.wordsIndex,
                    )
                }
            }
            .cleanListRow()

            Section {
                CaptureProtectedView {
                    LazyVGrid(columns: Self.choiceColumns, spacing: .small) {
                        ForEach(model.choices) { row in
                            WordChipView(word: row.word) {
                                model.pickWord(index: row)
                            }
                        }
                    }
                    .padding(.horizontal, .medium)
                    .frame(maxWidth: .scene.content.maxWidth)
                }
            }
            .cleanListRow()
        }
        .safeAreaButton {
            StateButton(
                text: Localized.Common.continue,
                state: model.buttonState,
                action: model.onContinue,
            )
        }
        .contentMargins([.top], .extraSmall, for: .scrollContent)
        .listSectionSpacing(.custom(.medium))
        .navigationTitle(model.title)
        .alertSheet($model.isPresentingAlertMessage)
        .detectScreenshots(kind: .phrase)
        .protectFromScreenRecording()
    }
}
