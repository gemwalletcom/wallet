// Copyright (c). Gem Wallet. All rights reserved.

import Components
import enum Gemstone.GemExploreSection
import enum Gemstone.GemExploreStat
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

public struct ExploreScene: View {
    @State private var model: ExploreSceneViewModel
    private let wallet: Wallet

    public init(model: ExploreSceneViewModel, wallet: Wallet) {
        _model = State(initialValue: model)
        self.wallet = wallet
    }

    public var body: some View {
        List {
            Section {
                ExploreSearchField(placeholder: model.searchPlaceholder, action: model.onSelectSearch)
            }
            .cleanListRow()

            switch model.state {
            case .loading:
                CenterLoadingView()
                    .cleanListRow(topOffset: .medium)
            case .noData:
                EmptyView()
            case let .error(error):
                Section {
                    StateErrorView(error: error) { await model.refresh(wallet: wallet) }
                }
            case let .data(sections):
                ForEach(sections, id: \.sectionId) { section in
                    sectionView(section)
                }
            }
        }
        .listSectionSpacing(.compact)
        .contentMargins(.top, .scene.top, for: .scrollContent)
        .refreshable { await model.refresh(wallet: wallet) }
        .navigationTitle(model.title)
        .navigationBarTitleDisplayMode(.inline)
        .taskOnce {
            Task { await model.refresh(wallet: wallet) }
        }
        .onChange(of: wallet.id) {
            Task { await model.refresh(wallet: wallet) }
        }
        .onChange(of: model.currency) {
            Task { await model.refresh(wallet: wallet) }
        }
    }
}

// MARK: - UI Components

extension ExploreScene {
    @ViewBuilder
    private func sectionView(_ section: GemExploreSection) -> some View {
        switch section {
        case let .markets(stats):
            Section {} footer: {
                ExploreCardsView(items: stats, id: \.title) { stat in
                    statView(stat)
                }
                .cleanListRow()
            }
        case let .assets(list, layout, scope, items):
            let header = HeaderNavigationLinkView(title: list.title, destination: model.listDestination(list: list, scope: scope))
            switch layout {
            case .cards:
                Section {} header: { header } footer: {
                    ExploreCardsView(items: items, id: \.asset.id) { item in
                        Button { model.onSelectAsset(item) } label: {
                            ExploreAssetCardView(row: item.row)
                        }
                        .buttonStyle(.plain)
                    }
                    .cleanListRow()
                }
            case .rows:
                Section {
                    ForEach(items, id: \.asset.id) { item in
                        NavigationCustomLink(with: ListAssetItemView(row: item.row)) {
                            model.onSelectAsset(item)
                        }
                    }
                    .listRowInsets(.assetListRowInsets)
                } header: { header }
            }
        }
    }

    @ViewBuilder
    private func statView(_ stat: GemExploreStat) -> some View {
        switch stat {
        case let .marketCap(value, change), let .volume(value, change):
            ExploreStatView(title: stat.title, value: value, change: change)
        case let .fearGreed(index, progress):
            FearGreedView(title: stat.title, index: index, progress: progress)
        }
    }
}
