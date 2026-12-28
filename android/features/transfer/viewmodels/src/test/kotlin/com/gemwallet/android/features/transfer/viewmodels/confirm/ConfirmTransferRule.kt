package com.gemwallet.android.features.transfer.viewmodels.confirm

import android.content.Context
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.domains.confirm.pack
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockSession
import com.gemwallet.android.ui.models.ToastPresenter
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.Wallet
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.job
import kotlinx.coroutines.test.TestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.runner.Description
import uniffi.gemstone.GemConfirmTransferServiceInterface
import uniffi.gemstone.GemTransferData

class ConfirmTransferRule(dispatcher: TestDispatcher, private val wallet: Wallet) : MainDispatcherRule(dispatcher) {

    val confirmation = ScriptedConfirmation()
    val confirmService = mockk<GemConfirmTransferServiceInterface> {
        every { confirmation(any(), any(), any(), any()) } returns confirmation
    }
    val toastPresenter = ToastPresenter()
    private var model: ConfirmTransferViewModel? = null

    fun viewModel(transfer: GemTransferData = mockGemTransferData()) = viewModel(SavedStateHandle(mapOf(RouteArgument.Params.key to requireNotNull(transfer.pack()))))

    fun viewModel(handle: SavedStateHandle) = ConfirmTransferViewModel(
        getSession = mockk<GetSession> {
            every { this@mockk() } returns MutableStateFlow(mockSession(wallet = wallet))
        },
        confirmService = confirmService,
        savedStateHandle = handle,
        observeRefreshInterval = mockk(relaxed = true),
        toastPresenter = toastPresenter,
        ioDispatcher = dispatcher,
        context = mockk<Context> {
            every { getString(any()) } answers { "${firstArg<Int>()}" }
            every { getString(any(), *anyVararg()) } answers { "${firstArg<Int>()}" }
        },
    ).also {
        model = it
        dispatcher.scheduler.advanceUntilIdle()
    }

    override fun finished(description: Description) {
        runTest(dispatcher) { model?.viewModelScope?.coroutineContext?.job?.cancelAndJoin() }
        super.finished(description)
    }
}
