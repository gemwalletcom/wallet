package com.gemwallet.android.features.explore.viewmodels

import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.model.Session
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockGemFormattedNumber
import com.gemwallet.android.testkit.mockSession
import com.wallet.core.primitives.Currency
import io.mockk.coEvery
import io.mockk.coVerifyOrder
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemExplore
import uniffi.gemstone.GemExploreSection
import uniffi.gemstone.GemExploreServiceInterface
import uniffi.gemstone.GemExploreStat
import uniffi.gemstone.GemExploreStatContent
import uniffi.gemstone.GemLoadState
import uniffi.gemstone.MarketMetric

@OptIn(ExperimentalCoroutinesApi::class)
class ExploreViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(testDispatcher)

    private val session = mockSession()
    private val sessionFlow = MutableStateFlow<Session?>(session)
    private val getSession = mockk<GetSession> {
        every { this@mockk.invoke() } returns sessionFlow
    }
    private val service = mockk<GemExploreServiceInterface>()
    private val loading = GemExplore(state = GemLoadState.Loading, sections = emptyList())
    private val shown = GemExplore(
        state = GemLoadState.Data,
        sections = listOf(GemExploreSection.Markets(stats = listOf(GemExploreStat(metric = MarketMetric.FEAR_GREED, content = GemExploreStatContent.Gauge(index = mockGemFormattedNumber(value = 64.0), progress = 0.64))))),
    )
    private val refreshed = GemExplore(state = GemLoadState.Data, sections = emptyList())

    private val viewModel by lazy { ExploreViewModel(getSession, service, testDispatcher) }

    @After
    fun tearDown() {
        viewModel.viewModelScope.cancel()
        testDispatcher.scheduler.advanceUntilIdle()
    }

    @Test
    fun `refresh passes the shown explore back and shows the answer`() = runTest(testDispatcher) {
        coEvery { service.refresh(any(), any()) } returnsMany listOf(shown, refreshed)

        val explore = viewModel.explore
        advanceUntilIdle()
        viewModel.refresh()
        advanceUntilIdle()

        coVerifyOrder {
            service.refresh(session.wallet.toGem(), loading)
            service.refresh(session.wallet.toGem(), shown)
        }
        assertEquals(refreshed, explore.value)
    }

    @Test
    fun `a currency change refreshes`() = runTest(testDispatcher) {
        coEvery { service.refresh(any(), any()) } returnsMany listOf(shown, refreshed)

        val explore = viewModel.explore
        advanceUntilIdle()
        sessionFlow.value = session.copy(currency = Currency.EUR)
        advanceUntilIdle()

        assertEquals(refreshed, explore.value)
    }
}
