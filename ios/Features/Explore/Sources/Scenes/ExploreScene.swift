// Copyright (c). Gem Wallet. All rights reserved.

import Components
import enum Gemstone.GemExploreSection
import GemstonePrimitives
import Primitives
import PrimitivesComponents
import Style
import SwiftUI

public struct ExploreScene: View {
    private let model: ExploreSceneViewModel
    private let wallet: Wallet

    public init(model: ExploreSceneViewModel, wallet: Wallet) {
        self.model = model
        self.wallet = wallet
    }

    public var body: some View {
        List {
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
        .listSectionSpacing(.custom(.small))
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
            Section {} header: {
                ExploreCardsView(items: stats, id: \.metric) { stat in
                    Button { model.onSelectMarket(stat.metric) } label: {
                        ExploreStatView(stat: stat)
                    }
                    .buttonStyle(.plain)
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
        case let .lists(lists, rows, hasMore):
            Section {
                SearchListItemsView(rows: rows)
                    .listRowInsets(.assetListRowInsets)
            } header: {
                if hasMore {
                    HeaderNavigationLinkView(title: model.listsTitle, destination: model.listsDestination(lists: lists))
                } else {
                    SectionHeaderView(title: model.listsTitle)
                }
            }
        }
    }
}
