package com.gemwallet.android.features.explore.viewmodels

import androidx.lifecycle.viewModelScope
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockGemChart
import com.gemwallet.android.testkit.mockGemChartData
import com.wallet.core.primitives.ChartPeriod
import com.wallet.core.primitives.Currency
import io.mockk.coEvery
import io.mockk.coVerifyOrder
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancel
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemChartPhase
import uniffi.gemstone.GemChartRate
import uniffi.gemstone.GemChartRequest
import uniffi.gemstone.GemChartResult
import uniffi.gemstone.GemChartSession
import uniffi.gemstone.GemChartStyle
import uniffi.gemstone.GemChartZoom
import uniffi.gemstone.GemExploreServiceInterface
import uniffi.gemstone.GemLoadState
import uniffi.gemstone.MarketMetric

@OptIn(ExperimentalCoroutinesApi::class)
class MarketChartViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(testDispatcher)

    private val data = GemChartPhase.Data(mockGemChartData())
    private val service = mockk<GemExploreServiceInterface> {
        every { newChartSession(any()) } answers {
            GemChartSession(
                metric = firstArg(), period = ChartPeriod.Month.toGem(), currency = Currency.USD.toGem(), rate = GemChartRate.Pending, chart = null, error = null, isLoading = true, isRefreshing = false,
                zoom = GemChartZoom(scale = 1.0, offset = 0.0),
                style = GemChartStyle.LINE, hasCandles = false, candles = emptyList(), candlesError = null, needsCandles = false,
            )
        }
        every { chartPhase(any()) } answers { if (firstArg<GemChartSession>().isLoading) GemChartPhase.Loading else data }
        coEvery { loadChart(any(), any(), any()) } answers {
            GemChartResult(request = GemChartRequest.Chart(secondArg(), thirdArg()), rate = null, state = GemLoadState.Data, chart = mockGemChart(), candles = emptyList())
        }
    }

    private val viewModel by lazy { MarketChartViewModel(service = service, metric = MarketMetric.FEAR_GREED, observeRefreshInterval = mockk(relaxed = true), ioDispatcher = testDispatcher) }

    @After
    fun tearDown() {
        viewModel.viewModelScope.cancel()
        testDispatcher.scheduler.advanceUntilIdle()
    }

    @Test
    fun `selecting a period loads the metric for that period`() = runTest(testDispatcher) {
        assertEquals(GemChartPhase.Loading, viewModel.chartUIState.value.phase)
        advanceUntilIdle()
        viewModel.setPeriod(ChartPeriod.Year)
        advanceUntilIdle()

        coVerifyOrder {
            service.loadChart(MarketMetric.FEAR_GREED, ChartPeriod.Month.toGem(), Currency.USD.toGem())
            service.loadChart(MarketMetric.FEAR_GREED, ChartPeriod.Year.toGem(), Currency.USD.toGem())
        }
        assertEquals(data, viewModel.chartUIState.value.phase)
        assertEquals(listOf(ChartPeriod.Week, ChartPeriod.Month, ChartPeriod.Year), viewModel.chartUIState.value.periods)
    }

    @Test
    fun `refresh loads the chart again and then stops refreshing`() = runTest(testDispatcher) {
        viewModel.chartUIState
        advanceUntilIdle()
        viewModel.refresh()
        advanceUntilIdle()

        coVerifyOrder {
            service.loadChart(MarketMetric.FEAR_GREED, ChartPeriod.Month.toGem(), Currency.USD.toGem())
            service.loadChart(MarketMetric.FEAR_GREED, ChartPeriod.Month.toGem(), Currency.USD.toGem())
        }
        assertFalse(viewModel.isRefreshing.value)
    }
}
