// Copyright (c). Gem Wallet. All rights reserved.

import Components
import struct Gemstone.GemSwapViewState
import InfoSheet
import Primitives
import Swap
import SwiftUI

struct SwapNavigationView: View {
    @Environment(\.viewModelFactory) private var viewModelFactory

    @State private var model: SwapSceneViewModel

    init(model: SwapSceneViewModel) {
        _model = State(initialValue: model)
    }

    var body: some View {
        SwapScene(model: model)
            .sheet(item: $model.isPresentingInfoSheet) {
                switch $0 {
                case let .info(type):
                    InfoSheetScene(model: type)
                case let .selectAsset(side):
                    SelectAssetNavigationStack(
                        model: viewModelFactory.selectAssetScene(
                            wallet: model.wallet,
                            selectType: model.selectAssetType(side: side),
                            selectAssetAction: model.onFinishAssetSelection,
                        ),
                    )
                case .swapDetails:
                    let state = model.detailsState
                    NavigationStack {
                        SwapDetailsView(
                            details: state.details,
                            providers: model.providersState(state),
                            pendingProviders: state.pendingProviders,
                            allowSelectProvider: state.allowsProviderSelection,
                            onSelectProvider: model.onSelectProvider,
                            onConfirm: model.onConfirmSwapDetails,
                        )
                    }
                    .sheetPresentation(.forCurrentDeviceSize(expandable: true))
                }
            }
    }
}
