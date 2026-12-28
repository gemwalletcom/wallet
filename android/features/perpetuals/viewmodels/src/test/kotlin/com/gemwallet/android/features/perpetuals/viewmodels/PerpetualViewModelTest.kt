package com.gemwallet.android.features.perpetuals.viewmodels

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.perpetual.cases.PerpetualObserver
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.application.transactions.cases.GetTransactions
import com.gemwallet.android.data.services.store.queries.PerpetualPositionsQuery
import com.gemwallet.android.data.services.store.queries.PerpetualQuery
import com.gemwallet.android.domains.confirm.ConfirmTransferInput
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockGemLeverageSelection
import com.gemwallet.android.testkit.mockGemPerpetualDetails
import com.gemwallet.android.testkit.mockGemPickerOption
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockPerpetual
import com.gemwallet.android.testkit.mockPerpetualData
import com.gemwallet.android.testkit.mockPerpetualPosition
import com.gemwallet.android.testkit.mockSession
import com.gemwallet.android.ui.models.StateViewType
import com.gemwallet.android.ui.models.actions.AmountTransactionAction
import com.gemwallet.android.ui.models.actions.ConfirmTransactionAction
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.ChartPeriod
import com.wallet.core.primitives.PerpetualData
import com.wallet.core.primitives.PerpetualDirection
import com.wallet.core.primitives.PerpetualId
import io.mockk.coEvery
import io.mockk.coVerify
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.ChartCandleStick
import uniffi.gemstone.GemCandleResult
import uniffi.gemstone.GemInfoTopic
import uniffi.gemstone.GemLoadState
import uniffi.gemstone.GemPerpetualDetailsServiceInterface
import uniffi.gemstone.GemPerpetualSubscription
import uniffi.gemstone.GemServiceException

@OptIn(ExperimentalCoroutinesApi::class)
class PerpetualViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val models = mutableListOf<PerpetualViewModel>()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(dispatcher)

    @After
    fun tearDown() {
        models.forEach { it.viewModelScope.cancel() }
        models.clear()
    }

    private val asset = mockAsset()

    private fun perpetualData(): PerpetualData = mockPerpetualData(perpetual = mockPerpetual(), asset = asset)

    private fun viewModel(
        service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList()) }
        },
        data: PerpetualData? = null,
        perpetuals: Flow<PerpetualData?> = flowOf(data),
        positions: PerpetualPositionsQuery = mockk(relaxed = true),
        observer: PerpetualObserver = mockk(relaxed = true) {
            every { chartUpdates } returns emptyFlow()
        },
    ): PerpetualViewModel {
        val session: GetSession = mockk {
            every { this@mockk.invoke() } returns MutableStateFlow(mockSession())
        }
        val perpetual: PerpetualQuery = mockk {
            every { this@mockk(any<AssetId>()) } returns perpetuals
            every { associatedAssets(any()) } returns flowOf(emptyList())
        }
        val transactions: GetTransactions = mockk {
            every { getTransactions(any(), any()) } returns emptyFlow()
            every { stored(any(), any()) } returns emptyList()
        }
        return PerpetualViewModel(
            perpetual,
            positions,
            transactions,
            observer,
            service,
            session,
            SavedStateHandle(mapOf(RouteArgument.AssetId.key to asset.id.toIdentifier())),
            dispatcher,
            mockk(relaxed = true),
        ).also { models.add(it) }
    }

    @Test
    fun `a price-only market update keeps the subscriptions and the position query`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList()) }
            every { candleSubscription(any(), any()) } answers { GemPerpetualSubscription.Candle(firstArg<uniffi.gemstone.Perpetual>().name, "1d") }
            every { marketSubscription(any()) } answers { GemPerpetualSubscription.MarketData(firstArg<uniffi.gemstone.Perpetual>().name) }
        }
        val markets = MutableStateFlow<PerpetualData?>(mockPerpetualData(perpetual = mockPerpetual(price = 1.0), asset = asset))
        val positions: PerpetualPositionsQuery = mockk(relaxed = true)
        val observer: PerpetualObserver = mockk(relaxed = true) {
            every { chartUpdates } returns emptyFlow()
        }
        val model = viewModel(service = service, perpetuals = markets, positions = positions, observer = observer)
        model.onScreenEnter()
        advanceUntilIdle()

        markets.value = mockPerpetualData(perpetual = mockPerpetual(price = 2.0), asset = asset)
        advanceUntilIdle()

        coVerify(exactly = 2) { observer.subscribe(any()) }
        coVerify(exactly = 0) { observer.unsubscribe(any()) }
        verify(exactly = 1) { positions(any(), any<PerpetualId>()) }
    }

    @Test
    fun `a price update while candles load keeps the load running`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } coAnswers {
                delay(1_000)
                GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList())
            }
        }
        val markets = MutableStateFlow<PerpetualData?>(mockPerpetualData(perpetual = mockPerpetual(price = 1.0), asset = asset))
        val model = viewModel(service = service, perpetuals = markets)
        backgroundScope.launch { model.chart.collect {} }
        runCurrent()

        advanceTimeBy(500)
        markets.value = mockPerpetualData(perpetual = mockPerpetual(price = 2.0), asset = asset)
        advanceUntilIdle()

        coVerify(exactly = 1) { service.candles(any()) }
        assertEquals(StateViewType.NoData, model.chart.value)
    }

    @Test
    fun `refreshing after a failed candle load asks Core again`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers {
                GemCandleResult(request = firstArg(), state = GemLoadState.Error(GemServiceException.Gateway("offline")), candles = emptyList())
            }
        }
        val model = viewModel(service = service, data = perpetualData())
        advanceUntilIdle()

        model.onRefresh()
        advanceUntilIdle()

        coVerify(exactly = 2) { service.candles(any()) }
        assertFalse(model.isRefreshing.value)
    }

    @Test
    fun `a new chart period asks Core for its candles`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList()) }
        }
        val model = viewModel(service = service, data = perpetualData())
        advanceUntilIdle()

        model.period(ChartPeriod.Week)
        advanceUntilIdle()

        assertEquals(ChartPeriod.Week, model.period.first { it == ChartPeriod.Week })
        coVerify(exactly = 1) { service.candles(match { it.period == uniffi.gemstone.ChartPeriod.WEEK }) }
    }

    @Test
    fun `refreshing asks Core for the stored data again`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList()) }
        }
        val model = viewModel(service = service)
        advanceUntilIdle()
        coVerify(exactly = 0) { service.refresh(any()) }

        model.onRefresh()
        advanceUntilIdle()

        assertFalse("the spinner stops once the answer lands", model.isRefreshing.value)
        coVerify(exactly = 1) { service.refresh(asset.id.toIdentifier()) }

        model.refreshPerpetual()
        advanceUntilIdle()
        coVerify(exactly = 2) { service.refresh(asset.id.toIdentifier()) }
    }

    @Test
    fun `a resume reloads the candles and only a pull shows the spinner`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList()) }
        }
        val model = viewModel(service = service, data = perpetualData())
        advanceUntilIdle()
        val inFlight = CompletableDeferred<Unit>()
        coEvery { service.candles(any()) } coAnswers {
            inFlight.await()
            GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList())
        }

        model.refreshPerpetual()
        advanceUntilIdle()
        assertFalse("returning to the screen reloads quietly", model.isRefreshing.value)
        inFlight.complete(Unit)
        advanceUntilIdle()
        coVerify(exactly = 2) { service.candles(any()) }

        model.onRefresh()
        assertTrue(model.isRefreshing.value)
        advanceUntilIdle()
        assertFalse(model.isRefreshing.value)
        coVerify(exactly = 3) { service.candles(any()) }
    }

    @Test
    fun `a refresh asked for as the screen opens reaches Core`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList()) }
        }
        val model = viewModel(service = service)

        model.refreshPerpetual()
        advanceUntilIdle()

        coVerify(exactly = 1) { service.refresh(asset.id.toIdentifier()) }
    }

    @Test
    fun `a pinch during a refresh keeps the candle request in flight`() = runTest(dispatcher) {
        val candles = (0L until 40L).map { ChartCandleStick(date = it * 60_000L, open = 1.0, high = 2.0, low = 0.5, close = 1.5, volume = 10.0) }
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = candles) }
        }
        val model = viewModel(service = service, data = perpetualData())
        advanceUntilIdle()

        val inFlight = CompletableDeferred<Unit>()
        coEvery { service.candles(any()) } coAnswers {
            inFlight.await()
            GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = candles)
        }
        model.onRefresh()
        advanceUntilIdle()
        repeat(3) {
            model.onZoom(1.5f, 1f)
            advanceUntilIdle()
        }
        inFlight.complete(Unit)
        advanceUntilIdle()

        coVerify(exactly = 2) { service.candles(any()) }
        assertFalse(model.isRefreshing.value)
    }

    @Test
    fun `closing a position without a perpetual does nothing`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            coEvery { candles(any()) } answers { GemCandleResult(request = firstArg(), state = GemLoadState.Data, candles = emptyList()) }
        }
        val model = viewModel(service = service)
        val confirm: ConfirmTransactionAction = mockk(relaxed = true)

        model.closePosition(confirm)

        assertNull(model.error.value)
        coVerify(exactly = 0) { service.closeTransfer(any(), any(), any()) }
    }

    @Test
    fun `a failed close reads the error instead of crashing the screen`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            every { closeTransfer(any(), any(), any()) } throws IllegalStateException("no position")
        }
        val model = viewModel(service = service, data = perpetualData())
        val confirm: ConfirmTransactionAction = mockk(relaxed = true)
        model.perpetual.first { it != null }

        model.closePosition(confirm)

        assertEquals("no position", model.error.value)
        verify(exactly = 0) { confirm(any()) }
        model.clearError()
        assertNull(model.error.value)
    }

    @Test
    fun `changing leverage offers the position leverages then confirms the pick`() = runTest(dispatcher) {
        val position = mockPerpetualPosition().toGem()
        val selection = mockGemLeverageSelection(options = listOf(mockGemPickerOption(value = 5u), mockGemPickerOption(value = 10u)), selected = mockGemPickerOption(value = 5u))
        val transfer = mockGemTransferData()
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            every { unavailableTopic() } returns null
            every { details(any(), any(), any(), any(), any()) } returns mockGemPerpetualDetails(position = position)
            every { leverageSelection(any(), position) } returns selection
            every { leverageTransfer(any(), any(), position, 10u) } returns transfer
        }
        val model = viewModel(service = service, data = perpetualData())
        val confirm: ConfirmTransactionAction = mockk(relaxed = true)
        model.details.first { it != null }

        model.selectLeverage()
        assertEquals(selection, model.leverageSelection.value)

        model.changeLeverage(10u, confirm)

        assertNull(model.leverageSelection.value)
        verify(exactly = 1) { service.leverageTransfer(any(), any(), position, 10u) }
        verify(exactly = 1) { confirm(ConfirmTransferInput(transfer)) }
    }

    @Test
    fun `closing a position sends it to Core and confirms its transfer`() = runTest(dispatcher) {
        val position = mockPerpetualPosition().toGem()
        val transfer = mockGemTransferData()
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            every { details(any(), any(), any(), any(), any()) } returns mockGemPerpetualDetails(position = position)
            every { closeTransfer(any(), any(), position) } returns transfer
        }
        val model = viewModel(service = service, data = perpetualData())
        val confirm: ConfirmTransactionAction = mockk(relaxed = true)
        model.details.first { it != null }

        model.closePosition(confirm)

        verify(exactly = 1) { service.closeTransfer(any(), any(), position) }
        verify(exactly = 1) { confirm(ConfirmTransferInput(transfer)) }
    }

    @Test
    fun `a failed position action reads the error`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            every { unavailableTopic() } returns null
            every { positionRequest(any(), any(), any(), any(), any()) } throws IllegalStateException("no market")
        }
        val model = viewModel(service = service, data = perpetualData())
        val amount: AmountTransactionAction = mockk(relaxed = true)
        model.perpetual.first { it != null }

        model.increasePosition(amount)

        assertEquals("no market", model.error.value)
        verify(exactly = 0) { amount(any(), any()) }
    }

    @Test
    fun `unavailable perps stops long short modify increase reduce and leverage`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
        }
        every { service.unavailableTopic() } returns GemInfoTopic.RegionUnavailable(country = "GB")
        val subject = viewModel(service = service, data = perpetualData())
        val amount: AmountTransactionAction = mockk(relaxed = true)
        advanceUntilIdle()
        assertNull(subject.infoSheet.value)

        subject.openPosition(PerpetualDirection.Long, amount)
        assertEquals(GemInfoTopic.RegionUnavailable(country = "GB"), subject.infoSheet.value)
        subject.infoSheet.value = null
        subject.openPosition(PerpetualDirection.Short, amount)
        assertEquals(GemInfoTopic.RegionUnavailable(country = "GB"), subject.infoSheet.value)
        val modify = mockk<() -> Unit>(relaxed = true)
        subject.infoSheet.value = null
        subject.modifyPosition(modify)
        assertEquals(GemInfoTopic.RegionUnavailable(country = "GB"), subject.infoSheet.value)
        subject.infoSheet.value = null
        subject.increasePosition(amount)
        assertEquals(GemInfoTopic.RegionUnavailable(country = "GB"), subject.infoSheet.value)
        subject.infoSheet.value = null
        subject.reducePosition(amount)
        assertEquals(GemInfoTopic.RegionUnavailable(country = "GB"), subject.infoSheet.value)
        subject.infoSheet.value = null
        subject.selectLeverage()
        assertEquals(GemInfoTopic.RegionUnavailable(country = "GB"), subject.infoSheet.value)
        assertNull(subject.leverageSelection.value)
        verify(exactly = 0) { service.leverageSelection(any(), any()) }
        verify(exactly = 0) { modify() }
        verify(exactly = 0) { service.positionRequest(any(), any(), any(), any(), any()) }
        verify(exactly = 0) { amount(any(), any()) }
    }

    @Test
    fun `unavailable perps keeps closing available`() = runTest(dispatcher) {
        val service: GemPerpetualDetailsServiceInterface = mockk(relaxed = true) {
            every { chartPeriod() } returns uniffi.gemstone.ChartPeriod.DAY
            every { unavailableTopic() } returns GemInfoTopic.RegionUnavailable(country = "GB")
            every { closeTransfer(any(), any(), any()) } throws IllegalStateException("no position")
        }
        val subject = viewModel(service = service, data = perpetualData())
        advanceUntilIdle()

        subject.closePosition(mockk(relaxed = true))
        assertEquals("no position", subject.error.value)
        verify(exactly = 0) { service.unavailableTopic() }
        verify(exactly = 0) { service.positionRequest(any(), any(), any(), any(), any()) }
        verify(exactly = 1) { service.closeTransfer(any(), any(), any()) }
        assertNull(subject.infoSheet.value)
    }
}
