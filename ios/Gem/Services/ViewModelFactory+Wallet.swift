// Copyright (c). Gem Wallet. All rights reserved.

import Assets
import Foundation
import class Gemstone.GemAddAssetService
import class Gemstone.GemAssetDetailsService
import class Gemstone.GemAssetSelectionService
import class Gemstone.GemChartService
import struct Gemstone.GemPaymentRecipient
import enum Gemstone.GemSelectAssetType
import class Gemstone.GemWalletHomeService
import GemstonePrimitives
import GemstoneServices
import Localization
import Primitives
import PrimitivesComponents
import Store
import SwiftUI
import Wallet

public extension ViewModelFactory {
    @MainActor
    func assetScene(
        wallet: Wallet,
        asset: Asset,
        isPresentingSelectedAssetInput: Binding<SelectedAssetInput?>,
        onSelectPerpetuals: VoidAction,
    ) -> AssetSceneViewModel {
        AssetSceneViewModel(
            service: Gemstone.GemAssetDetailsService(
                assets: assetsService,
                balances: balanceService,
                transactions: transactionsService,
                banners: bannerService,
                swap: swapService,
                explorer: explorerService,
                priceAlerts: priceAlertService,
                stream: streamSubscriptionService,
                deeplinks: deeplinkService,
                session: walletSessionService,
            ),
            preferences: observablePreferences,
            input: AssetSceneInput(wallet: wallet, asset: asset),
            isPresentingSelectedAssetInput: isPresentingSelectedAssetInput,
            onSelectPerpetuals: onSelectPerpetuals,
        )
    }

    @MainActor
    func addressDetailsScene(chainAddress: ChainAddress) -> AddressDetailsSceneViewModel {
        AddressDetailsSceneViewModel(
            chainAddress: chainAddress,
            service: addressDetailsService,
        )
    }

    @MainActor
    func portfolioScene(wallet: Wallet, defaultType: PortfolioType) -> PortfolioSceneViewModel {
        PortfolioSceneViewModel(wallet: wallet, service: portfolioService, preferences: observablePreferences, defaultType: defaultType)
    }

    @MainActor
    func walletScene(
        wallet: Wallet,
        isPresentingSelectedAssetInput: Binding<SelectedAssetInput?>,
        isPresentingWallets: Binding<Bool>,
        isPresentingSheet: Binding<WalletSheetType?>,
    ) -> WalletSceneViewModel {
        WalletSceneViewModel(
            service: walletHomeService(),
            observablePreferences: observablePreferences,
            observableWalletPreferences: observableWalletPreferences,
            wallet: wallet,
            isPresentingSelectedAssetInput: isPresentingSelectedAssetInput,
            isPresentingWallets: isPresentingWallets,
            isPresentingSheet: isPresentingSheet,
        )
    }

    @MainActor
    func walletSearchScene(
        wallet: Wallet,
        onDismissSearch: VoidAction,
        onSelectAssetAction: AssetAction,
        onAddToken: VoidAction,
    ) -> WalletSearchSceneViewModel {
        WalletSearchSceneViewModel(
            wallet: wallet,
            service: assetSelectionService(),
            recentModel: RecentAssetsViewModel(walletId: wallet.id, types: GemSelectAssetType.walletSearch.flow().recentActivityTypes().map { $0.toPrimitives() }, service: recentAssetsService),
            onDismissSearch: onDismissSearch,
            onSelectAssetAction: onSelectAssetAction,
            onAddToken: onAddToken,
        )
    }

    @MainActor
    func networkAssetsScene(wallet: Wallet, chain: Chain, onManageAssets: @escaping () -> Void) -> NetworkAssetsSceneViewModel {
        NetworkAssetsSceneViewModel(wallet: wallet, chain: chain, service: walletHomeService(), onManageAssets: onManageAssets)
    }

    private func walletHomeService() -> GemWalletHomeService {
        GemWalletHomeService(
            balances: balanceService,
            discovery: assetDiscoveryService,
            banners: bannerService,
            walletPreferences: walletPreferencesService,
            preferences: preferencesService,
            session: walletSessionService,
        )
    }

    private func assetSelectionService() -> GemAssetSelectionService {
        GemAssetSelectionService(
            search: searchService,
            balances: balanceService,
            recentActivity: recentAssetsService,
            preferences: preferencesService,
            perpetuals: perpetualService,
            session: walletSessionService,
            swap: swapService,
        )
    }

    @MainActor
    func chartScene(
        asset: Asset,
        onSetPriceAlert: @escaping (Asset) -> Void,
        onSelectAddress: @escaping @MainActor @Sendable (ChainAddress) -> Void,
    ) -> ChartSceneViewModel {
        ChartSceneViewModel(
            service: Gemstone.GemChartService(
                api: apiClient,
                assets: assetsService,
                price: priceService,
                preferences: preferencesService,
                explorer: explorerService,
                priceAlerts: priceAlertService,
            ),
            preferences: observablePreferences,
            asset: asset,
            onSetPriceAlert: onSetPriceAlert,
            onSelectAddress: onSelectAddress,
        )
    }

    @MainActor
    func addAssetScene(wallet: Wallet) -> AddAssetSceneViewModel {
        AddAssetSceneViewModel(
            wallet: wallet,
            service: Gemstone.GemAddAssetService(assets: assetsService, balances: balanceService, explorer: explorerService),
        )
    }

    @MainActor
    func selectAssetScene(selectType: GemSelectAssetType, selectAssetAction: AssetAction = .none) -> SelectAssetSceneViewModel? {
        currentWallet().map { selectAssetScene(wallet: $0, selectType: selectType, selectAssetAction: selectAssetAction) }
    }

    @MainActor
    func selectAssetScene(
        wallet: Wallet,
        selectType: GemSelectAssetType,
        recipient: GemPaymentRecipient? = .none,
        selectAssetAction: AssetAction = .none,
        chains: [Chain] = [],
    ) -> SelectAssetSceneViewModel {
        SelectAssetSceneViewModel(
            wallet: wallet,
            selectType: selectType,
            recipient: recipient,
            service: assetSelectionService(),
            paymentService: paymentService,
            recentAssetsService: recentAssetsService,
            selectAssetAction: selectAssetAction,
            chains: chains,
        )
    }

    @MainActor
    func assetsResultsScene(
        wallet: Wallet,
        destination: Scenes.AssetsResults,
        onSelectAsset: @escaping (Asset) -> Void,
    ) -> AssetsResultsSceneViewModel {
        AssetsResultsSceneViewModel(
            wallet: wallet,
            service: assetSelectionService(),
            request: WalletSearchQuery(
                walletId: wallet.id,
                searchBy: destination.searchQuery,
                scope: destination.scope,
            ),
            title: destination.title ?? Localized.Assets.title,
            onSelectAsset: onSelectAsset,
        )
    }
}
