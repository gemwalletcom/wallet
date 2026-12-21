package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.ext.toGem
import com.gemwallet.android.features.transfer.viewmodels.confirm.ScriptedConfirmation.Call
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockHyperCoreBtc
import com.gemwallet.android.ui.R
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.FeePriority
import io.mockk.every
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmException
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemConfirmSnapshot
import uniffi.gemstone.GemLocalizedText
import uniffi.gemstone.GemPerpetualConfirmedAction
import uniffi.gemstone.GemRecipient
import uniffi.gemstone.GemSubmitMessage
import uniffi.gemstone.GemSubmitOutcome
import uniffi.gemstone.GemSubmitResult
import uniffi.gemstone.TransactionInputType
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelRetryTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val asset = mockHyperCoreBtc()
    private val account = mockAccount(chain = Chain.HyperCore)
    private val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = "recipient"), value = BigInteger.ONE)
    private val ready = mockGemConfirmSnapshot(phase = GemConfirmPhase.READY, action = GemConfirmAction.EXECUTE)
    private val failed = mockGemConfirmSnapshot(phase = GemConfirmPhase.FAILED, action = GemConfirmAction.LOAD)
    private var afterSubmit: GemConfirmSnapshot? = null
    private val scripted = ScriptedConfirmation { call ->
        when (call) {
            is Call.Load -> if (call.revision == 1uL) failed.copy(revision = call.revision) else ready.copy(revision = call.revision)
            Call.Reload, Call.Refresh -> nextRevision()
            is Call.StartSend -> if (sendStarts) current.copy(phase = GemConfirmPhase.SENDING, action = null) else null
            Call.CancelSend -> current.copy(phase = GemConfirmPhase.READY, action = GemConfirmAction.EXECUTE)
            Call.Submit -> afterSubmit
            else -> null
        }
    }

    @get:Rule
    val confirm = ConfirmTransferRule(testDispatcher, account)

    @Test
    fun theRetryButtonAndTheTimerStartANewLoad() = runTest(testDispatcher) {
        val viewModel = viewModel()
        advanceUntilIdle()
        assertEquals(GemConfirmAction.LOAD, viewModel.snapshot.value?.action)

        viewModel.retryLoad()
        advanceUntilIdle()

        assertEquals(1, scripted.count<Call.Reload>())
        assertEquals(2, scripted.count<Call.Load>())
        assertEquals(GemConfirmAction.EXECUTE, viewModel.snapshot.value?.action)

        viewModel.refresh()
        advanceUntilIdle()

        assertEquals(1, scripted.count<Call.Refresh>())
        assertEquals(3, scripted.count<Call.Load>())
    }

    @Test
    fun everyCommandReReadsTheSnapshot() = runTest(testDispatcher) {
        val gate = CompletableDeferred<Unit>()
        val scripted = ScriptedConfirmation(onLoad = { revision -> if (revision > 1uL) gate.await() }) { call ->
            when (call) {
                is Call.Load -> ready.copy(revision = call.revision)
                is Call.SelectFee, is Call.SelectFeeAsset, is Call.SelectPaymentAsset, Call.Refresh, Call.Reload -> nextRevision()
                else -> null
            }
        }
        every { confirm.confirmService.confirmation(any(), transfer, any(), any()) } returns scripted
        val viewModel = confirm.viewModel(transfer)
        advanceUntilIdle()
        val commands = listOf<() -> Unit>(
            { viewModel.changeFeePriority(FeePriority.Fast) },
            { viewModel.changeFeeAsset(asset.id) },
            { viewModel.changePaymentAsset(asset.id) },
            { viewModel.refresh() },
            { viewModel.verificationBridge.onDataCollectionComplete("""{"type":"IC_COMPLETE"}""") },
        )

        commands.forEach { command ->
            command()
            advanceUntilIdle()
            assertEquals(scripted.current, viewModel.snapshot.value)
        }
        assertEquals(6uL, viewModel.snapshot.value?.revision)
    }

    @Test
    fun confirmStartsTheSendOfTheShownRevision() = runTest(testDispatcher) {
        val viewModel = readyViewModel()
        val shown = checkNotNull(viewModel.snapshot.value).revision

        viewModel.confirm { _, _ -> assertEquals(GemConfirmPhase.SENDING, viewModel.snapshot.value?.phase) }

        assertEquals(listOf(Call.StartSend(shown)), scripted.calls.filterIsInstance<Call.StartSend>())
    }

    @Test
    fun aTapCoreRefusesAsksForNoAuthentication() = runTest(testDispatcher) {
        val viewModel = readyViewModel()
        scripted.sendStarts = false

        viewModel.confirm { _, _ -> fail("a refused tap asks for no authentication") }
        advanceUntilIdle()

        assertEquals(0, scripted.count<Call.Submit>())
    }

    @Test
    fun aFailedSendShowsItsErrorAndConfirmSendsAgainWithoutReloading() = runTest(testDispatcher) {
        val viewModel = readyViewModel()
        val sendFailed = ready.copy(revision = scripted.current.revision, phase = GemConfirmPhase.READY)
        afterSubmit = sendFailed
        scripted.outcome = GemSubmitOutcome.Failed(GemConfirmException.Broadcast("rejected"))

        viewModel.confirm { _, onSuccess -> onSuccess() }
        advanceUntilIdle()

        assertNotNull(viewModel.executeErrorText.value)
        assertEquals(sendFailed, viewModel.snapshot.value)

        viewModel.dismissExecuteError()
        viewModel.confirm { _, onSuccess -> onSuccess() }
        advanceUntilIdle()

        assertNotNull(viewModel.executeErrorText.value)
        assertEquals(2, scripted.count<Call.Submit>())
        assertEquals(2, scripted.count<Call.Load>())
    }

    @Test
    fun aCancelledSignerShowsNoError() = runTest(testDispatcher) {
        val viewModel = readyViewModel()
        afterSubmit = ready.copy(revision = scripted.current.revision)
        scripted.outcome = GemSubmitOutcome.Cancelled

        viewModel.confirm { _, onSuccess -> onSuccess() }
        advanceUntilIdle()

        assertNull(viewModel.executeErrorText.value)
        assertEquals(scripted.current, viewModel.snapshot.value)
    }

    @Test
    fun aCancelledAuthenticationCancelsTheSend() = runTest(testDispatcher) {
        val viewModel = readyViewModel()

        var cancelAuth: (() -> Unit)? = null
        viewModel.confirm { onCancel, _ ->
            assertEquals(GemConfirmPhase.SENDING, viewModel.snapshot.value?.phase)
            cancelAuth = onCancel
        }

        checkNotNull(cancelAuth).invoke()
        assertEquals(listOf(Call.StartSend(2u), Call.CancelSend), scripted.calls.takeLast(2))
        assertEquals(GemConfirmAction.EXECUTE, viewModel.snapshot.value?.action)
        assertEquals(0, scripted.count<Call.Submit>())
    }

    @Test
    fun aConfirmedOrderShowsItsToastOnWhicheverScreenTheUserLandsOn() = runTest(testDispatcher) {
        val viewModel = readyViewModel()
        scripted.outcome = GemSubmitOutcome.Done(
            GemSubmitResult.Sent(
                hashes = listOf("0xhash"),
                message = GemSubmitMessage.Confirmed(GemLocalizedText.PerpetualConfirmed(GemPerpetualConfirmedAction.Open(uniffi.gemstone.PerpetualDirection.LONG))),
            ),
        )

        viewModel.confirm { _, onSuccess -> onSuccess() }
        advanceUntilIdle()

        assertEquals("0xhash", viewModel.sentTransactionHash.value)
        val toast = confirm.toastPresenter.toastEvents.first()
        assertEquals(R.string.perpetual_open_direction.toString(), toast.title)
        assertEquals(R.drawable.ic_check_circle, toast.image)
    }

    private fun viewModel(): ConfirmTransferViewModel {
        every { confirm.confirmService.confirmation(any(), transfer, any(), any()) } returns scripted
        return confirm.viewModel(transfer)
    }

    private fun TestScope.readyViewModel(): ConfirmTransferViewModel {
        val viewModel = viewModel()
        advanceUntilIdle()
        viewModel.retryLoad()
        advanceUntilIdle()
        return viewModel
    }

    private fun ConfirmTransferViewModel.retryLoad() = confirm { _, _ -> fail("a failed load retries without authentication") }
}
