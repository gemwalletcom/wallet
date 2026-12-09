// Copyright (c). Gem Wallet. All rights reserved.

import Components
import GemstonePrimitives
import Localization
import PrimitivesComponents
import QRScanner
import Style
import SwiftUI

struct AddNodeScene: View {
    @State private var model: AddNodeSceneViewModel
    @State private var isPresentingUrl: URL?
    @FocusState private var focusedField: Field?
    enum Field: Int, Hashable {
        case address
    }

    private let onDismiss: (() -> Void)?

    init(model: AddNodeSceneViewModel, onDismiss: (() -> Void)? = nil) {
        _model = State(initialValue: model)
        self.onDismiss = onDismiss
    }

    var body: some View {
        List {
            networkSection
            inputView
            nodeInfoView
        }
        .onChange(of: model.urlInputModel.text) {
            model.onChangeInput()
        }
        .debouncedTask(id: model.loadTrigger, interval: GemConstants.nodeCheckDebounce) {
            await model.load()
        }
        .safeAreaButton {
            StateButton(
                text: model.actionButtonTitle,
                state: model.buttonState,
                action: onSelectImport,
            )
        }
        .onAppear {
            focusedField = .address
        }
        .frame(maxWidth: .infinity)
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
        .toolbarDismissItem(type: .close, placement: .topBarLeading)
        .sheet(isPresented: $model.isPresentingScanner) {
            QRScannerNavigationStack(scanType: .url, action: onHandleScan(_:))
        }
        .alertSheet($model.isPresentingAlertMessage)
        .safariSheet(url: $isPresentingUrl)
    }
}

// MARK: - UI Components

extension AddNodeScene {
    private var networkSection: some View {
        Section(Localized.Transfer.network) {
            ChainView(model: model.chainModel)
        }
    }

    @ViewBuilder
    private var inputView: some View {
        Section {
            InputValidationField(
                model: $model.urlInputModel,
                placeholder: model.inputFieldTitle,
                onClean: { model.loadTrigger = nil },
            ) {
                HStack(spacing: .small) {
                    ListButton(image: Images.System.paste, action: onSelectPaste)
                    ListButton(image: Images.System.qrCodeViewfinder, action: onSelectScan)
                }
            }
            .focused($focusedField, equals: .address)
            .autocorrectionDisabled()
            .textInputAutocapitalization(.never)
            .submitLabel(.done)
            .onSubmit(onSubmitUrl)
        }
        if case let .error(error) = model.state {
            ListItemErrorView(
                errorTitle: model.errorTitle,
                error: error,
                infoAction: { isPresentingUrl = model.customNodeRefusedUrl },
            )
        }
    }

    @ViewBuilder
    private var nodeInfoView: some View {
        switch model.state {
        case .noData, .loading, .error:
            EmptyView()
        case let .data(result):
            Section {
                ForEach(Array(result.enumerated()), id: \.offset) {
                    ListItemView(field: $0.element)
                }
            }
        }
        if model.showsWarning {
            warningSection
        }
    }

    private var warningSection: some View {
        Section {
            ListItemView(model: model.warningModel)
        }
    }
}

// MARK: - Actions

extension AddNodeScene {
    private func onSubmitUrl() {
        focusedField = nil
        model.onSubmitInput()
    }

    private func onSelectPaste() {
        guard let content = Clipboard.paste() else { return }
        model.setInput(content.trim())
        focusedField = nil
    }

    private func onSelectImport() {
        Task {
            if await model.importFoundNode() {
                onDismiss?()
            }
        }
    }

    private func onHandleScan(_ result: String) {
        model.setInput(result)
        focusedField = nil
    }

    private func onSelectScan() {
        model.isPresentingScanner = true
    }
}
