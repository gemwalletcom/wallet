import Components
import struct Gemstone.GemPerpetualButtonRow
import struct Gemstone.GemPerpetualPositionDetail
import struct Gemstone.GemPerpetualPositionRow
import GemstonePrimitives
import GemstoneServices
import InfoSheet
import Localization
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

public struct PerpetualScene: View {
    @Environment(\.scenePhase) private var scenePhase

    @Bindable var model: PerpetualSceneViewModel

    public init(model: PerpetualSceneViewModel) {
        self.model = model
    }

    public var body: some View {
        let details = model.details

        return List {
            Section {} header: {
                PerpetualChartSection(
                    chart: model.chart,
                    position: details.position,
                    onPeriodChange: model.onPeriodChange,
                )
            }
            .fullWidthSection()

            ForEach(details.sections, id: \.title) { section in
                switch section {
                case let .position(rows):
                    if let positionRow = details.positionRow {
                        Section {
                            positionContent(positionRow, rows: rows, allowsActions: details.allowsActions)
                        } header: {
                            Text(section.title)
                        }
                    }
                case let .info(buttons, rows):
                    buttonsSection(buttons, isEnabled: details.allowsActions)
                    Section(header: Text(section.title)) {
                        ForEach(rows, id: \.self) { row in
                            GemListRowView(row: row, onInfo: model.onInfo)
                        }
                    }
                }
            }

            if !details.associatedAssets.isEmpty {
                Section {
                    ForEach(details.associatedAssets, id: \.asset.id) { associatedAsset in
                        NavigationLink(value: Scenes.Asset(asset: associatedAsset.asset.toPrimitives())) {
                            ListAssetItemView(row: associatedAsset.row)
                        }
                    }
                }
            }

            if !model.transactionSections.isEmpty {
                TransactionsList(sections: model.transactionSections, onEndReached: model.onTransactionsEndReached)
                    .listRowInsets(.assetListRowInsets)
            }
        }
        .listSectionSpacing(.compact)
        .scrollDisabled(model.chart.isPinching)
        .navigationTitle(details.title)
        .navigationBarTitleDisplayMode(.inline)
        .sheet(item: $model.isPresentingInfoSheet) {
            InfoSheetScene(model: $0)
        }
        .sheet(item: $model.isPresentingLeverage) {
            SelectableListNavigationStack(
                model: SelectableListViewModel(leverage: $0),
                onConfirm: model.onFinishLeverage,
                listContent: { option, _ in ListItemView(title: option.displayText) },
            )
        }
        .alert(
            model.modifyTitle,
            presenting: $model.isPresentingModifyAlert,
            sensoryFeedback: .warning,
            actions: { _ in
                ForEach(details.modifyButtons, id: \.button) { row in
                    Button(row.button.title, role: row.tone == .negative ? .destructive : nil) {
                        model.onSelectButton(row.button)
                    }
                }
                Button(Localized.Common.cancel, role: .cancel) {}
            },
        )
        .refreshable {
            await model.load()
        }
        .task(id: model.perpetual.id) {
            await model.observeMarket()
        }
        .onChange(of: scenePhase, model.onScenePhaseChange)
    }

    private func buttonsSection(_ buttons: [GemPerpetualButtonRow], isEnabled: Bool) -> some View {
        Section {
            HStack(spacing: Spacing.medium) {
                ForEach(buttons, id: \.button) { row in
                    Button(row.button.title) { model.onSelectButton(row.button) }
                        .frame(maxWidth: .infinity)
                        .buttonStyle(row.tone.buttonStyle)
                        .accessibilityIdentifier("\(row.button)_button")
                }
            }
            .opacity(isEnabled ? 1 : .medium)
            .disabled(!isEnabled)
        }
    }

    @ViewBuilder
    private func positionContent(_ row: GemPerpetualPositionRow, rows: [GemPerpetualPositionDetail], allowsActions: Bool) -> some View {
        ListAssetItemView(row: row.row)

        ForEach(rows, id: \.kind) { detail in
            switch detail.kind {
            case .pnl:
                GemListRowView(row: detail.row)
                    .numericTransition(for: detail.row)
            case .autoclose where allowsActions:
                NavigationCustomLink(
                    with: GemListRowView(row: detail.row, onInfo: model.onInfo),
                    action: model.onSelectAutoclose,
                )
            case .autoclose, .size, .entryPrice, .liquidationPrice, .margin, .fundingPayments:
                GemListRowView(row: detail.row, onInfo: model.onInfo)
            }
        }
    }
}
