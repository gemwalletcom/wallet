// Copyright (c). Gem Wallet. All rights reserved.

import Components
import GemstoneServices
import Primitives
import SwiftUI
import Transfer
import WalletConnector

struct WalletConnectorNavigationStack: View {
    @Environment(\.viewModelFactory) private var viewModelFactory

    private let type: WalletConnectorSheetType
    private let presenter: WalletConnectorPresenter

    @State private var isSending = false

    init(
        type: WalletConnectorSheetType,
        presenter: WalletConnectorPresenter,
    ) {
        self.type = type
        self.presenter = presenter
    }

    var body: some View {
        NavigationStack {
            Group {
                switch type {
                case let .transferData(data):
                    ConfirmTransferNavigationView(
                        model: viewModelFactory.confirmTransferScene(
                            wallet: data.payload.wallet,
                            data: data.payload.transferData,
                            simulation: data.payload.simulation,
                            onComplete: { result in
                                if let transactionId = result.transactionId {
                                    data.delegate(.success(transactionId))
                                }
                            },
                        ),
                        onDismiss: { presenter.complete(type: type) },
                        onSendingChange: { isSending = $0 },
                    )
                case let .signMessage(data):
                    SignMessageNavigationView(
                        model: viewModelFactory.signMessageScene(
                            request: data.payload,
                            confirmTransferDelegate: data.delegate,
                        ),
                        onComplete: { presenter.complete(type: type) },
                    )
                case let .authentication(data):
                    AuthenticationNavigationView(
                        model: viewModelFactory.authenticationScene(
                            request: data.payload,
                            confirmTransferDelegate: data.delegate,
                        ),
                        onComplete: { presenter.complete(type: type) },
                    )
                case let .connectionProposal(data):
                    ConnectionProposalScene(
                        model: ConnectionProposalSceneViewModel(
                            confirmTransferDelegate: data.delegate,
                            pairingProposal: data.payload,
                        ),
                        onComplete: { presenter.complete(type: type) },
                    )
                }
            }
            .interactiveDismissDisabled(true)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarDismissItem(isEnabled: !isSending) { presenter.cancelSheet(type: type) }
            }
        }
    }
}

private struct SignMessageNavigationView: View {
    @State private var model: SignMessageSceneViewModel
    private let onComplete: () -> Void

    init(
        model: SignMessageSceneViewModel,
        onComplete: @escaping () -> Void,
    ) {
        _model = State(initialValue: model)
        self.onComplete = onComplete
    }

    var body: some View {
        SignMessageScene(model: model, onComplete: onComplete)
            .sheet(item: $model.presentedSheet) { sheet in
                switch sheet {
                case .payloadDetails:
                    SignMessagePayloadDetails(model: model)
                case let .addressDetails(chainAddress):
                    AddressDetailsDestination(chainAddress: chainAddress)
                }
            }
    }
}

private struct AuthenticationNavigationView: View {
    @State private var model: AuthenticationSceneViewModel
    private let onComplete: () -> Void

    init(
        model: AuthenticationSceneViewModel,
        onComplete: @escaping () -> Void,
    ) {
        _model = State(initialValue: model)
        self.onComplete = onComplete
    }

    var body: some View {
        AuthenticationScene(model: model, onComplete: onComplete)
            .sheet(item: $model.presentedSheet) { sheet in
                switch sheet {
                case .payloadDetails:
                    SignMessagePayloadDetails(model: model)
                case let .addressDetails(chainAddress):
                    AddressDetailsDestination(chainAddress: chainAddress)
                }
            }
    }
}
