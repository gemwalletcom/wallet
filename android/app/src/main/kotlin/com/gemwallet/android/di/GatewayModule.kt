package com.gemwallet.android.di

import android.content.Context
import com.gemwallet.android.data.password.TinkGemPreferences
import com.gemwallet.android.data.services.gemstone.stores.GemstonePreferencesStore
import com.gemwallet.android.data.services.gemstone.stream.GemstoneStreamConnection
import com.gemwallet.android.data.services.gemstone.stream.WebSocketConnectable
import com.gemwallet.android.data.services.nativeprovider.NativeProvider
import com.gemwallet.android.ext.GemConstants
import com.gemwallet.android.ext.toGem
import com.wallet.core.primitives.PlatformStore
import dagger.Lazy
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.qualifiers.ApplicationContext
import dagger.hilt.components.SingletonComponent
import okhttp3.OkHttpClient
import uniffi.gemstone.AlienProvider
import uniffi.gemstone.GemAppStartService
import uniffi.gemstone.GemAppStartServiceInterface
import uniffi.gemstone.GemAssetDiscoveryService
import uniffi.gemstone.GemAssetStore
import uniffi.gemstone.GemAssetsService
import uniffi.gemstone.GemAuthService
import uniffi.gemstone.GemBalanceService
import uniffi.gemstone.GemBannerService
import uniffi.gemstone.GemChartService
import uniffi.gemstone.GemChartServiceInterface
import uniffi.gemstone.GemConfigService
import uniffi.gemstone.GemDeviceKeyService
import uniffi.gemstone.GemDeviceService
import uniffi.gemstone.GemExploreService
import uniffi.gemstone.GemExploreServiceInterface
import uniffi.gemstone.GemExplorerService
import uniffi.gemstone.GemFiatQuoteService
import uniffi.gemstone.GemFiatQuoteServiceInterface
import uniffi.gemstone.GemFiatService
import uniffi.gemstone.GemFiatStore
import uniffi.gemstone.GemFileStore
import uniffi.gemstone.GemGateway
import uniffi.gemstone.GemNftService
import uniffi.gemstone.GemNodeService
import uniffi.gemstone.GemNotificationsService
import uniffi.gemstone.GemPaymentService
import uniffi.gemstone.GemPaymentServiceInterface
import uniffi.gemstone.GemPerpetualService
import uniffi.gemstone.GemPortfolioService
import uniffi.gemstone.GemPortfolioServiceInterface
import uniffi.gemstone.GemPortfolioStore
import uniffi.gemstone.GemPreferencesService
import uniffi.gemstone.GemPriceAlertService
import uniffi.gemstone.GemPriceService
import uniffi.gemstone.GemRecentActivityService
import uniffi.gemstone.GemRewardsService
import uniffi.gemstone.GemRewardsServiceInterface
import uniffi.gemstone.GemScanService
import uniffi.gemstone.GemSearchService
import uniffi.gemstone.GemSearchStore
import uniffi.gemstone.GemSecureStore
import uniffi.gemstone.GemServiceStatus
import uniffi.gemstone.GemServiceStatusInterface
import uniffi.gemstone.GemSimulationService
import uniffi.gemstone.GemSimulationServiceInterface
import uniffi.gemstone.GemStaticApiClient
import uniffi.gemstone.GemSupportService
import uniffi.gemstone.GemSupportServiceInterface
import uniffi.gemstone.GemSupportStore
import uniffi.gemstone.GemWalletConfigurationService
import uniffi.gemstone.GemWalletPreferencesService
import uniffi.gemstone.GemWalletService
import uniffi.gemstone.GemWalletSessionService
import javax.inject.Named
import javax.inject.Singleton
import kotlin.time.toJavaDuration
import uniffi.gemstone.GemApiClient as GemstoneApiClient
import uniffi.gemstone.GemDeviceApiClient as GemstoneDeviceApiClient

@InstallIn(SingletonComponent::class)
@Module
object GatewayModule {

    @Singleton
    @Provides
    fun provideGemSecureStore(@ApplicationContext context: Context): GemSecureStore = TinkGemPreferences(context)

    @Singleton
    @Provides
    fun provideAlienProvider(okHttpClient: OkHttpClient): AlienProvider = NativeProvider(httpClient = okHttpClient)

    @Provides
    @Singleton
    fun provideGateway(alienProvider: AlienProvider, nodes: GemNodeService, securePreferences: GemSecureStore, assetStore: GemAssetStore, @ApplicationContext context: Context): GemGateway = GemGateway(
        alienProvider,
        nodes = nodes,
        preferences = GemstonePreferencesStore(
            sharedPreferences = context.getSharedPreferences("gateway_preferences", Context.MODE_PRIVATE),
        ),
        securePreferences = securePreferences,
        assetStore = assetStore,
    )

    @Provides
    @Singleton
    fun provideGemstoneApiClient(alienProvider: AlienProvider): GemstoneApiClient = GemstoneApiClient(alienProvider)

    @Provides
    @Singleton
    @Named("registration")
    fun provideDeviceRegistrationApiClient(alienProvider: AlienProvider, deviceKeyService: GemDeviceKeyService): GemstoneDeviceApiClient = GemstoneDeviceApiClient(alienProvider, deviceKeyService)

    @Provides
    @Singleton
    fun provideGemstoneDeviceApiClient(alienProvider: AlienProvider, deviceKeyService: GemDeviceKeyService, deviceService: Lazy<GemDeviceService>): GemstoneDeviceApiClient = GemstoneDeviceApiClient(alienProvider, deviceKeyService)
        .apply { setDeviceSyncPreflight(deviceService.get()) }

    @Provides
    @Singleton
    fun provideGemWalletConfigurationService(apiClient: GemstoneDeviceApiClient, bannerService: GemBannerService, walletPreferencesService: GemWalletPreferencesService): GemWalletConfigurationService =
        GemWalletConfigurationService(apiClient, bannerService, walletPreferencesService)

    @Provides
    @Singleton
    fun provideGemSearchService(
        apiClient: GemstoneApiClient,
        assetsService: GemAssetsService,
        balanceService: GemBalanceService,
        priceService: GemPriceService,
        perpetualService: GemPerpetualService,
        searchStore: GemSearchStore,
    ): GemSearchService = GemSearchService(apiClient, assetsService, balanceService, priceService, perpetualService, searchStore)

    @Provides
    @Singleton
    fun provideGemExploreService(apiClient: GemstoneDeviceApiClient, searchService: GemSearchService, priceService: GemPriceService): GemExploreService = GemExploreService(apiClient, searchService, priceService)

    @Provides
    fun provideGemExploreServiceInterface(service: GemExploreService): GemExploreServiceInterface = service

    @Provides
    @Singleton
    fun provideGemAppStartService(
        configService: GemConfigService,
        bannerService: GemBannerService,
        assetsService: GemAssetsService,
        balanceService: GemBalanceService,
        discoveryService: GemAssetDiscoveryService,
        nftService: GemNftService,
        walletConfigurationService: GemWalletConfigurationService,
        walletService: GemWalletService,
        deviceService: GemDeviceService,
        supportService: GemSupportService,
        nodeService: GemNodeService,
    ): GemAppStartService = GemAppStartService(configService, bannerService, assetsService, balanceService, discoveryService, nftService, walletConfigurationService, walletService, deviceService, supportService, nodeService)

    @Provides
    fun provideGemAppStartServiceInterface(service: GemAppStartService): GemAppStartServiceInterface = service

    @Provides
    @Singleton
    fun provideGemSupportService(apiClient: GemstoneDeviceApiClient, store: GemSupportStore, fileStore: GemFileStore, alienProvider: AlienProvider, notificationsService: GemNotificationsService, nodeService: GemNodeService, session: GemWalletSessionService): GemSupportService =
        GemSupportService(apiClient, store, fileStore, alienProvider, notificationsService, nodeService, session)

    @Provides
    @Singleton
    fun provideGemRewardsService(
        apiClient: GemstoneDeviceApiClient,
        authService: GemAuthService,
        balanceService: GemBalanceService,
        walletSessionService: GemWalletSessionService,
        configService: GemConfigService,
    ): GemRewardsServiceInterface = GemRewardsService(apiClient, authService, balanceService, walletSessionService, configService)

    @Provides
    @Singleton
    fun provideGemFiatService(apiClient: GemstoneDeviceApiClient, assetsService: GemAssetsService, store: GemFiatStore): GemFiatService = GemFiatService(apiClient, assetsService, store)

    @Provides
    fun provideGemFiatQuoteService(
        fiatService: GemFiatService,
        balanceService: GemBalanceService,
        walletSessionService: GemWalletSessionService,
        recentActivityService: GemRecentActivityService,
        configService: GemConfigService,
        authService: GemAuthService,
    ): GemFiatQuoteServiceInterface = GemFiatQuoteService(fiatService, balanceService, walletSessionService, recentActivityService, configService, authService)

    @Provides
    @Singleton
    fun provideGemPortfolioService(apiClient: GemstoneDeviceApiClient, store: GemPortfolioStore, priceService: GemPriceService, perpetualService: GemPerpetualService, preferencesService: GemPreferencesService): GemPortfolioService =
        GemPortfolioService(apiClient, store, priceService, perpetualService, preferencesService)

    @Provides
    fun provideGemPortfolioServiceInterface(service: GemPortfolioService): GemPortfolioServiceInterface = service

    @Provides
    @Singleton
    fun provideGemStaticApiClient(alienProvider: AlienProvider): GemStaticApiClient = GemStaticApiClient(alienProvider)

    @Provides
    @Singleton
    fun provideGemChartService(
        apiClient: GemstoneApiClient,
        assetsService: GemAssetsService,
        priceService: GemPriceService,
        preferencesService: GemPreferencesService,
        explorerService: GemExplorerService,
        priceAlertService: GemPriceAlertService,
    ): GemChartService = GemChartService(apiClient, assetsService, priceService, preferencesService, explorerService, priceAlertService)

    @Provides
    @Singleton
    fun provideGemConfigService(apiClient: GemstoneApiClient, preferencesService: GemPreferencesService, platformStore: PlatformStore): GemConfigService = GemConfigService(apiClient, preferencesService, platformStore.toGem())

    @Provides
    @Singleton
    fun provideGemScanService(okHttpClient: OkHttpClient, deviceKeyService: GemDeviceKeyService): GemScanService = GemScanService(
        GemstoneDeviceApiClient(
            NativeProvider(
                httpClient = okHttpClient.newBuilder()
                    .callTimeout(GemConstants.scanTimeout.toJavaDuration())
                    .build(),
            ),
            deviceKeyService,
        ),
    )

    @Provides
    @Singleton
    fun provideGemPaymentService(alienProvider: AlienProvider, assetsService: GemAssetsService, balanceService: GemBalanceService): GemPaymentService = GemPaymentService(alienProvider, assetsService, balanceService)

    @Provides
    @Singleton
    fun provideGemServiceStatus(okHttpClient: OkHttpClient, connection: WebSocketConnectable): GemServiceStatusInterface {
        val httpClient = okHttpClient.newBuilder()
            .callTimeout(GemConstants.serviceStatusTimeout.toJavaDuration())
            .build()
        return GemServiceStatus(NativeProvider(httpClient = httpClient), GemstoneStreamConnection(connection))
    }

    @Provides
    @Singleton
    fun provideGemGemSimulationService(alienProvider: AlienProvider, nodes: GemNodeService): GemSimulationService = GemSimulationService(alienProvider, nodes)

    @Provides
    @Singleton
    fun provideGemSimulationServiceInterface(service: GemSimulationService): GemSimulationServiceInterface = service

    @Provides
    fun provideGemSupportServiceInterface(service: GemSupportService): GemSupportServiceInterface = service

    @Provides
    fun provideGemChartServiceInterface(service: GemChartService): GemChartServiceInterface = service

    @Provides
    @Singleton
    fun providePaymentServiceInterface(service: GemPaymentService): GemPaymentServiceInterface = service
}
