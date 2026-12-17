package com.gemwallet.android.features.wallet.viewmodels

import android.util.Log
import com.gemwallet.android.application.assets.cases.GetActiveAssetsInfo
import com.gemwallet.android.application.assets.cases.GetWalletHomeState
import com.gemwallet.android.application.preferences.cases.ObservablePreferences
import com.gemwallet.android.application.preferences.cases.ObservableWalletPreferences
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.domains.asset.aggregates.AssetInfoDataAggregate
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.model.Session
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockAssetInfoDataAggregate
import com.gemwallet.android.testkit.mockGemWalletHomeViewState
import com.gemwallet.android.testkit.mockSession
import com.gemwallet.android.testkit.mockWallet
import com.wallet.core.primitives.Chain
import io.mockk.coVerify
import io.mockk.every
import io.mockk.mockk
import io.mockk.mockkStatic
import io.mockk.unmockkStatic
import io.mockk.verify
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestCoroutineScheduler
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemNftEntry
import uniffi.gemstone.GemWalletHomeServiceInterface
import uniffi.gemstone.GemWalletHomeViewState

@OptIn(ExperimentalCoroutinesApi::class)
class WalletViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(testDispatcher)

    private val activeAssetsFlow = MutableStateFlow(
        listOf(
            mockAssetInfoDataAggregate(asset = mockAsset(id = mockAssetId(chain = Chain.Solana), name = "Solana", symbol = "SOL", decimals = 9u), pinned = true),
            mockAssetInfoDataAggregate(asset = mockAsset(id = mockAssetId(chain = Chain.Ethereum), name = "Ethereum", symbol = "ETH", decimals = 18u)),
        ),
    )

    private val service = mockk<GemWalletHomeServiceInterface>(relaxed = true)
    private val getActiveAssetsInfo = object : GetActiveAssetsInfo {
        override fun assetsInfo(): StateFlow<List<AssetInfoDataAggregate>> = activeAssetsFlow
    }
    private val homeState = MutableStateFlow<GemWalletHomeViewState?>(
        mockGemWalletHomeViewState(
            pinnedAssetIds = listOf(mockAssetId(chain = Chain.Solana).toIdentifier()),
            assetIds = listOf(mockAssetId(chain = Chain.Ethereum).toIdentifier()),
        ),
    )
    private val getWalletHomeState = object : GetWalletHomeState {
        override fun walletHomeState(): StateFlow<GemWalletHomeViewState?> = homeState

        override fun walletCollections(): StateFlow<List<GemNftEntry>> = MutableStateFlow(emptyList())
    }
    private val session = MutableStateFlow<Session?>(null)
    private val initialLoad = MutableSharedFlow<Unit>(replay = 1).apply { tryEmit(Unit) }
    private val walletPreferences = object : ObservableWalletPreferences {
        override fun initialLoadChanges(): Flow<Unit> = initialLoad
    }
    private val getSession = object : GetSession {
        override fun invoke(): StateFlow<Session?> = session
    }

    @Before
    fun setUp() {
        mockkStatic(Log::class)
        every { Log.e(any(), any(), any()) } returns 0
    }

    @After
    fun tearDown() {
        unmockkStatic(Log::class)
    }

    @Test
    fun `the first frame already shows the home state's sections`() = runTest(testDispatcher) {
        val viewModel = createViewModel()

        assertEquals(listOf(activeAssetsFlow.value[0]), viewModel.pinnedAssets.value)
        assertEquals(listOf(activeAssetsFlow.value[1]), viewModel.unpinnedAssets.value)
    }

    @Test
    fun `the sections follow the ids of a new home state`() = runTest(testDispatcher) {
        val viewModel = createViewModel()
        advanceUntilIdle()

        homeState.value = mockGemWalletHomeViewState(
            pinnedAssetIds = listOf(mockAssetId(chain = Chain.Ethereum).toIdentifier()),
            assetIds = listOf(mockAssetId(chain = Chain.Solana).toIdentifier()),
        )
        advanceUntilIdle()

        assertEquals(listOf(activeAssetsFlow.value[1]), viewModel.pinnedAssets.value)
        assertEquals(listOf(activeAssetsFlow.value[0]), viewModel.unpinnedAssets.value)
    }

    @Test
    fun `the loading row ends when core reports the first load and opening the screen loads nothing`() = runTest(testDispatcher) {
        var loading = true
        every { service.showsInitialLoading() } answers { loading }
        session.value = mockSession(wallet = mockWallet())

        val viewModel = createViewModel()
        advanceUntilIdle()

        assertTrue(viewModel.isLoadingAssets.value)
        loading = false
        initialLoad.emit(Unit)
        advanceUntilIdle()

        assertFalse(viewModel.isLoadingAssets.value)
        coVerify(exactly = 0) { service.refresh() }
        coVerify(exactly = 0) { service.refreshNfts() }
    }

    @Test
    fun `hiding balances writes the preference off the main thread`() = runTest(testDispatcher) {
        val preferences = mockk<ObservablePreferences>(relaxed = true)
        val ioDispatcher = StandardTestDispatcher(TestCoroutineScheduler())
        val viewModel = createViewModel(preferences = preferences, ioDispatcher = ioDispatcher)

        viewModel.hideBalances()
        advanceUntilIdle()

        verify(exactly = 0) { preferences.hideBalances() }

        ioDispatcher.scheduler.advanceUntilIdle()

        verify(exactly = 1) { preferences.hideBalances() }
    }

    private fun createViewModel(preferences: ObservablePreferences = mockk(relaxed = true), ioDispatcher: CoroutineDispatcher = testDispatcher) = WalletViewModel(
        service = service,
        getActiveAssetsInfo = getActiveAssetsInfo,
        getWalletHomeState = getWalletHomeState,
        getSession = getSession,
        preferences = preferences,
        walletPreferences = walletPreferences,
        ioDispatcher = ioDispatcher,
        context = mockk(relaxed = true),
    )
}
