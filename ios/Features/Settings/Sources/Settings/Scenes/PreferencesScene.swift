// Copyright (c). Gem Wallet. All rights reserved.

import Components
import enum Gemstone.GemListRow
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

public struct PreferencesScene: View {
    @Environment(\.openURL) private var openURL

    @State private var model: PreferencesSceneViewModel

    public init(model: PreferencesSceneViewModel) {
        _model = State(initialValue: model)
    }

    public var body: some View {
        List {
            GemGroupSections(rows: model.sections) { row in
                content(for: row)
                    .listRowInsets(.assetListRowInsets)
            }
        }
        .contentMargins(.top, .scene.top, for: .scrollContent)
        .listSectionSpacing(.compact)
        .navigationTitle(model.title)
        .sheet(item: $model.isPresentingSheet) { sheet in
            switch sheet {
            case .leverage:
                WheelPickerSheet(
                    title: model.leverageTitle,
                    options: model.leverageOptions,
                    selection: model.perpetualLeverage,
                    onConfirm: { model.perpetualLeverage = $0 },
                )
            case .marginType:
                WheelPickerSheet(
                    title: model.marginTypeTitle,
                    options: model.marginTypeOptions,
                    selection: model.perpetualMarginType,
                    onConfirm: { model.perpetualMarginType = $0 },
                )
            case .takeProfit:
                WheelPickerSheet(
                    title: model.takeProfitTitle,
                    options: model.takeProfitOptions,
                    selection: model.perpetualTakeProfit,
                    onConfirm: { model.perpetualTakeProfit = $0 },
                )
            case .stopLoss:
                WheelPickerSheet(
                    title: model.stopLossTitle,
                    options: model.stopLossOptions,
                    selection: model.perpetualStopLoss,
                    onConfirm: { model.perpetualStopLoss = $0 },
                )
            }
        }
    }

    @ViewBuilder
    private func content(for row: GemListRow) -> some View {
        switch row.action() {
        case .currency:
            link(row, to: Scenes.Currency())
        case .language:
            NavigationCustomLink(with: GemListRowView(row: row), action: onSelectLanguage)
        case .appearance:
            link(row, to: Scenes.Appearance())
        case .networks:
            link(row, to: Scenes.Chains())
        case .contacts:
            link(row, to: Scenes.Contacts())
        default:
            if case .picker = row {
                GemListRowView(row: row, onSelect: model.onSelect)
                    .padding(.leading, Sizing.image.asset - .tiny)
            } else {
                GemListRowView(row: row, onToggle: model.onToggle)
            }
        }
    }

    private func link(_ row: GemListRow, to scene: some Hashable) -> some View {
        NavigationLink(value: scene) {
            GemListRowView(row: row)
        }
    }
}

// MARK: - Actions

extension PreferencesScene {
    private func onSelectLanguage() {
        if let settingsURL = URL(string: UIApplication.openSettingsURLString) {
            openURL(settingsURL)
        }
    }
}
