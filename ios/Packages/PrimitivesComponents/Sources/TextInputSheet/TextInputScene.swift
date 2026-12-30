// Copyright (c). Gem Wallet. All rights reserved.

import Components
import Localization
import Style
import SwiftUI

public struct TextInputScene<ViewModel: TextInputViewModelProtocol>: View {
    @Environment(\.dismiss) private var dismiss

    @State private var model: ViewModel
    @State private var isPresentingAlertMessage: AlertMessage?
    @FocusState private var isFocused: Bool

    private let onComplete: () -> Void

    public init(model: ViewModel, onComplete: @escaping () -> Void) {
        _model = State(initialValue: model)
        self.onComplete = onComplete
    }

    public var body: some View {
        NavigationStack {
            List {
                Section {
                    FloatTextField(model.placeholder, text: $model.text)
                        .focused($isFocused)
                        .autocorrectionDisabled()
                        .textInputAutocapitalization(.never)
                        .submitLabel(.done)
                        .onSubmit(onSubmit)
                } footer: {
                    if let footer = model.footer {
                        Text(footer)
                    }
                }
            }
            .listStyle(.insetGrouped)
            .contentMargins(.top, .scene.top, for: .scrollContent)
            .navigationTitle(model.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarDismissItem()
                ToolbarConfirmItem(isEnabled: !model.isActionDisabled, isLoading: model.isLoading, action: onSubmit)
            }
            .onAppear {
                isFocused = true
            }
            .alertSheet($isPresentingAlertMessage)
        }
    }
}

// MARK: - Actions

extension TextInputScene {
    private func onSubmit() {
        guard !model.isLoading, !model.isActionDisabled else { return }
        Task {
            do {
                try await model.action()
                onComplete()
                dismiss()
            } catch {
                isPresentingAlertMessage = AlertMessage(title: Localized.Errors.errorOccurred, error: error)
            }
        }
    }
}
