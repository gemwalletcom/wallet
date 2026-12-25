// Copyright (c). Gem Wallet. All rights reserved.

import Components
import FiatConnect
import InfoSheet
import Perpetuals
import Primitives
import PrimitivesComponents
import Stake
import SwiftUI
import Transfer

struct AmountNavigationView: View {
    @Environment(\.viewModelFactory) private var viewModelFactory
    @State private var model: AmountSceneViewModel

    init(model: AmountSceneViewModel) {
        _model = State(initialValue: model)
    }

    var body: some View {
        AmountScene(model: model)
            .onChangeBindQuery(model.assetQuery, action: model.onChangeAssetBalance)
            .sheet(item: $model.isPresentingSheet) {
                switch $0 {
                case let .infoAction(sheet):
                    InfoSheetScene(sheet: sheet, onAction: model.onInfoAction)
                case let .fiatConnect(assetAddress, wallet):
                    NavigationStack {
                        FiatConnectNavigationView(
                            model: viewModelFactory.fiatScene(assetAddress: assetAddress, wallet: wallet),
                        )
                        .navigationBarTitleDisplayMode(.inline)
                        .toolbarDismissItem()
                    }
                case let .leverageSelector(selection):
                    WheelPickerSheet(
                        title: selection.title,
                        options: selection.options,
                        selection: selection.selected,
                        onConfirm: model.onChangeLeverage,
                    )
                case let .autoclose(session, row):
                    AutocloseSheet(
                        session: session,
                        row: row,
                        onComplete: model.onAutocloseComplete,
                    )
                }
            }
            .navigationBarTitleDisplayMode(.inline)
            .navigationDestination(keyedBy: DelegationValidator.self) { validator in
                if let stake = model.stake {
                    ValidatorSelectScene(
                        model: viewModelFactory.validatorSelectScene(
                            chain: validator.chain,
                            input: stake.stakeInput,
                            selectValidator: model.onValidatorSelected,
                        ),
                    )
                }
            }
    }
}
