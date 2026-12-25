package com.gemwallet.android.features.transfer.viewmodels.receive

import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.connection.cases.ObserveRefreshInterval
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.features.transfer.viewmodels.receive.LightningReceiveViewModel.State
import com.gemwallet.android.model.Session
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockGemCopy
import com.gemwallet.android.testkit.mockGemLightningReceive
import com.gemwallet.android.testkit.mockSession
import com.gemwallet.android.testkit.mockWallet
import com.gemwallet.android.ui.models.ToastPresenter
import com.wallet.core.primitives.WalletId
import io.mockk.coEvery
import io.mockk.coVerify
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemLightningReceiveState
import uniffi.gemstone.GemLightningServiceInterface
import uniffi.gemstone.GemServiceException

@OptIn(ExperimentalCoroutinesApi::class)
class LightningReceiveViewModelTest {

    private val dispatcher = StandardTestDispatcher()
    private val models = mutableListOf<LightningReceiveViewModel>()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(dispatcher)

    @After
    fun tearDown() {
        models.forEach { it.viewModelScope.cancel() }
        models.clear()
    }

    private val walletId = "multicoin_0xabc"
    private val receive = mockGemLightningReceive(copy = mockGemCopy(value = "lnbc1invoice"))
    private val service = mockk<GemLightningServiceInterface>(relaxed = true) {
        coEvery { receive(walletId) } returns receive
        coEvery { receiveState(walletId, any()) } returns GemLightningReceiveState.PENDING
    }

    private val sessions = MutableStateFlow<Session?>(mockSession(wallet = mockWallet(id = WalletId(walletId))))

    private fun model(): LightningReceiveViewModel {
        val session: GetSession = mockk { every { this@mockk.invoke() } returns sessions }
        val refreshInterval: ObserveRefreshInterval = mockk { every { refreshIntervalMillis(any()) } returns flowOf(REFRESH_MILLIS) }
        return LightningReceiveViewModel(service, session, refreshInterval, ToastPresenter(), dispatcher, mockk(relaxed = true)).also {
            models.add(it)
            it.onOpen()
        }
    }

    @Test
    fun `a locked wallet asks to unlock and any other failure is unavailable`() = runTest(dispatcher) {
        coEvery { service.receive(walletId) } throws GemServiceException.Cancelled()
        val locked = model()
        runCurrent()

        coEvery { service.receive(walletId) } throws GemServiceException.Core("storage")
        val unavailable = model()
        runCurrent()

        assertEquals(State.Locked, locked.state.value)
        assertEquals(State.Unavailable, unavailable.state.value)
    }

    @Test
    fun `a received payment closes the screen and an expired invoice is replaced`() = runTest(dispatcher) {
        val model = model()
        runCurrent()

        coEvery { service.receiveState(walletId, receive.copy.value) } returns GemLightningReceiveState.EXPIRED
        model.refresh()
        runCurrent()
        coVerify(exactly = 2) { service.receive(walletId) }

        coEvery { service.receiveState(walletId, receive.copy.value) } returns GemLightningReceiveState.RECEIVED
        model.refresh()
        runCurrent()
        assertEquals(State.Received, model.state.value)
    }

    @Test
    fun `reopening after a payment asks for a new invoice of the current wallet`() = runTest(dispatcher) {
        val other = "multicoin_0xdef"
        val otherReceive = mockGemLightningReceive(copy = mockGemCopy(value = "lnbc1other"))
        coEvery { service.receive(other) } returns otherReceive
        coEvery { service.receiveState(walletId, any()) } returns GemLightningReceiveState.RECEIVED
        val model = model()
        runCurrent()
        model.refresh()
        runCurrent()

        model.onClose()
        model.onRetry()
        runCurrent()
        assertEquals("an unlock that answers late must not reopen the screen", State.Loading, model.state.value)
        sessions.value = mockSession(wallet = mockWallet(id = WalletId(other)))
        model.onOpen()
        runCurrent()

        assertEquals(State.Ready(otherReceive), model.state.value)
    }

    private companion object {
        const val REFRESH_MILLIS = 4_000L
    }
}
