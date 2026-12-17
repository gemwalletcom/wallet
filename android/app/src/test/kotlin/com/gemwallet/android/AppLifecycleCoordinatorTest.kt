package com.gemwallet.android

import android.util.Log
import androidx.lifecycle.LifecycleOwner
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.model.Session
import com.gemwallet.android.testkit.mockSession
import com.gemwallet.android.testkit.mockWallet
import com.wallet.core.primitives.WalletId
import io.mockk.coEvery
import io.mockk.coVerify
import io.mockk.coVerifyOrder
import io.mockk.every
import io.mockk.mockk
import io.mockk.mockkStatic
import io.mockk.unmockkStatic
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Before
import org.junit.Test
import uniffi.gemstone.GemAppStartServiceInterface

@OptIn(ExperimentalCoroutinesApi::class)
class AppLifecycleCoordinatorTest {

    private val first = mockWallet(id = WalletId("multicoin_0x1"))
    private val second = mockWallet(id = WalletId("multicoin_0x2"))
    private val sessions = MutableStateFlow<Session?>(mockSession(wallet = first))
    private val owner = mockk<LifecycleOwner>()
    private val appStartService = mockk<GemAppStartServiceInterface> {
        coEvery { run() } returns emptyList()
        coEvery { setupWallet(any()) } returns emptyList()
        coEvery { refreshWallet(any()) } returns emptyList()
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
    fun `app start runs once per process across foregrounds`() = runTest {
        val coordinator = coordinator()

        coordinator.onStart(owner)
        coordinator.onStop(owner)
        coordinator.onStart(owner)
        advanceUntilIdle()

        coVerify(exactly = 1) { appStartService.run() }
        coVerify(exactly = 1) { appStartService.setupWallet(first.toGem()) }
    }

    @Test
    fun `each wallet switch sets up that wallet once`() = runTest {
        val coordinator = coordinator()
        coordinator.onStart(owner)
        advanceUntilIdle()

        sessions.value = mockSession(wallet = first.copy(name = "Renamed"))
        advanceUntilIdle()
        sessions.value = mockSession(wallet = second)
        advanceUntilIdle()

        coVerify(exactly = 1) { appStartService.setupWallet(first.toGem()) }
        coVerify(exactly = 1) { appStartService.setupWallet(second.toGem()) }
        coVerifyOrder {
            appStartService.setupWallet(first.toGem())
            appStartService.refreshWallet(first.toGem())
            appStartService.setupWallet(second.toGem())
            appStartService.refreshWallet(second.toGem())
        }
    }

    @Test
    fun `a wallet removed and imported again is set up again`() = runTest {
        val coordinator = coordinator()
        coordinator.onStart(owner)
        advanceUntilIdle()

        sessions.value = null
        advanceUntilIdle()
        sessions.value = mockSession(wallet = first)
        advanceUntilIdle()

        coVerify(exactly = 2) { appStartService.setupWallet(first.toGem()) }
    }

    private fun TestScope.coordinator() = AppLifecycleCoordinator(
        deviceObserver = mockk(relaxed = true),
        streamObserver = mockk(relaxed = true),
        hyperliquidObserver = mockk(relaxed = true),
        connectionStatusObserver = mockk(relaxed = true),
        transactionStatusService = mockk(relaxed = true),
        walletConnectCoordinator = mockk(relaxed = true),
        lightningSessionObserver = mockk(relaxed = true),
        deviceKeyService = mockk(relaxed = true),
        appStartService = appStartService,
        getSession = mockk<GetSession> { every { this@mockk.invoke() } returns sessions },
        ioDispatcher = StandardTestDispatcher(testScheduler),
    )
}
