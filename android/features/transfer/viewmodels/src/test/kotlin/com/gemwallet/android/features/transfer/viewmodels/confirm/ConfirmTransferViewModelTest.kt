package com.gemwallet.android.features.transfer.viewmodels.confirm

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.domains.confirm.pack
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.features.transfer.viewmodels.confirm.ScriptedConfirmation.Call
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.AcquireAssetRequest
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.GetAssetAction
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import com.gemwallet.android.testkit.mockGemConfirmViewState
import com.gemwallet.android.testkit.mockGemRecipient
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockWallet
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.Currency
import com.wallet.core.primitives.WalletId
import io.mockk.verify
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.FeePriority
import uniffi.gemstone.GemAcquireAsset
import uniffi.gemstone.GemAcquireOption
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmException
import uniffi.gemstone.GemConfirmFeeSelection
import uniffi.gemstone.GemInfoAction
import uniffi.gemstone.GemLocalizedText
import uniffi.gemstone.GemNetworkFeeChange
import uniffi.gemstone.GemPerpetualConfirmedAction
import uniffi.gemstone.GemSubmitMessage
import uniffi.gemstone.GemSubmitOutcome
import uniffi.gemstone.GemSubmitResult
import uniffi.gemstone.GemSwapPairSelection
import uniffi.gemstone.PerpetualDirection
import uniffi.gemstone.confirmErrorInfo

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelTest {

    private val dispatcher = UnconfinedTestDispatcher()
    private val wallet = mockWallet()
    private val asset = mockAsset(id = mockAssetId(chain = Chain.Ethereum), name = "Ethereum", symbol = "ETH", decimals = 18u)
    private val usdt = mockAssetId(chain = Chain.Ethereum, tokenId = "0xdAC17F958D2ee523a2206206994597C13D831ec7")
    private val fastFee = GemNetworkFeeChange(selection = GemConfirmFeeSelection.Priority(FeePriority.FAST))

    @get:Rule
    val confirm = ConfirmTransferRule(dispatcher, wallet)

    @Test
    fun malformedParamsNeverBecomeARequest() = runTest(dispatcher) {
        val viewModel = confirm.viewModel(SavedStateHandle(mapOf(RouteArgument.Params.key to "not a packed payload")))

        assertNull(viewModel.snapshot.value)
        verify(exactly = 0) { confirm.confirmService.confirmation(any(), any(), any(), any()) }
    }

    @Test
    fun theLatestParamsReplaceTheEarlierOnesWhateverTheirSize() = runTest(dispatcher) {
        val first = mockGemTransferData(recipient = mockGemRecipient(memo = "first"))
        val second = mockGemTransferData(recipient = mockGemRecipient(memo = "m".repeat(64 * 1024)))
        val handle = SavedStateHandle(mapOf(RouteArgument.Params.key to requireNotNull(first.pack())))
        confirm.viewModel(handle)

        handle[RouteArgument.Params.key] = requireNotNull(second.pack())
        advanceUntilIdle()

        verify(exactly = 1) { confirm.confirmService.confirmation(wallet.toGem(), first, any(), any()) }
        verify(exactly = 1) { confirm.confirmService.confirmation(wallet.toGem(), second, any(), any()) }
    }

    @Test
    fun aRequestForAnotherWalletIsConfirmedForThatWallet() = runTest(dispatcher) {
        val connected = mockWallet(id = WalletId("wallet-2"), name = "Connected")
        val transfer = mockGemTransferData()
        val viewModel = confirm.viewModel(SavedStateHandle())

        viewModel.init(transfer, wallet = connected)
        advanceUntilIdle()

        verify(exactly = 1) { confirm.confirmService.confirmation(connected.toGem(), transfer, any(), any()) }
        verify(exactly = 0) { confirm.confirmService.confirmation(wallet.toGem(), any(), any(), any()) }
    }

    @Test
    fun initForTheSameTransferKeepsTheScreenAsItIs() = runTest(dispatcher) {
        val transfer = mockGemTransferData()
        val viewModel = confirm.viewModel(transfer)
        viewModel.changeFee(fastFee)
        advanceUntilIdle()
        val calls = confirm.confirmation.calls.toList()

        viewModel.init(transfer)
        advanceUntilIdle()

        verify(exactly = 1) { confirm.confirmService.confirmation(any(), any(), any(), any()) }
        assertEquals(calls, confirm.confirmation.calls)
        assertEquals(2uL, viewModel.snapshot.value?.revision)
    }

    @Test
    fun everyCommandShowsItsRevisionWhileThatRevisionLoads() = runTest(dispatcher) {
        confirm.confirmation.answer = { awaitCancellation() }
        val viewModel = confirm.viewModel()
        val commands = listOf<Pair<Call, () -> Unit>>(
            Call.ChangeFee(fastFee) to { viewModel.changeFee(fastFee) },
            Call.SelectPaymentAsset(usdt.toIdentifier()) to { viewModel.changePaymentAsset(usdt) },
            Call.Refresh to { viewModel.refresh() },
            Call.Reload to { viewModel.reload() },
            Call.Reload to { viewModel.verificationBridge.onDataCollectionComplete("""{"type":"IC_COMPLETE"}""") },
        )

        assertEquals(listOf(Call.Preload(1u), Call.Load(1u)), confirm.confirmation.calls)
        commands.forEachIndexed { index, (call, command) ->
            command()
            advanceUntilIdle()

            val revision = index.toULong() + 2u
            assertEquals(listOf(call, Call.Preload(revision), Call.Load(revision)), confirm.confirmation.calls.takeLast(3))
            assertEquals(revision, viewModel.snapshot.value?.revision)
        }
    }

    @Test
    fun aRetryTapReloadsOnce() = runTest(dispatcher) {
        confirm.confirmation.answer = { revision -> if (revision == 1uL) mockGemConfirmSnapshot(action = GemConfirmAction.LOAD) else awaitCancellation() }
        val viewModel = confirm.viewModel()

        repeat(2) { viewModel.confirm(1u) { _, _ -> fail("a retry asks for no authentication") } }
        advanceUntilIdle()

        assertEquals(1, confirm.confirmation.calls.count { it == Call.Reload })
    }

    @Test
    fun anErrorSheetOpensEachTimeCoreSendsIt() = runTest(dispatcher) {
        val info = confirmErrorInfo(GemConfirmException.ScanMalicious(), emptyList(), Currency.USD.toGem(), asset.id.toIdentifier(), asset.id.toIdentifier())
        val withSheet = mockGemConfirmSnapshot(viewState = mockGemConfirmViewState(sheet = info))
        confirm.confirmation.answer = { withSheet }
        val viewModel = confirm.viewModel()

        assertNotNull(viewModel.presentedErrorSheet.value)
        assertEquals(Call.SheetShown(1u), confirm.confirmation.calls.last())

        viewModel.dismissErrorSheet()
        confirm.confirmation.answer = { mockGemConfirmSnapshot() }
        viewModel.refresh()
        advanceUntilIdle()
        assertNull("a load without a sheet leaves it closed", viewModel.presentedErrorSheet.value)

        confirm.confirmation.answer = { withSheet }
        viewModel.reload()
        advanceUntilIdle()
        assertNotNull(viewModel.presentedErrorSheet.value)
    }

    @Test
    fun anErrorSheetLeadsToTheAssetItOffers() = runTest(dispatcher) {
        val problem = GemConfirmException.InsufficientNetworkFee(asset = asset.toGem(), requirement = null)
        val viewModel = confirm.viewModel()

        viewModel.showErrorSheet(requireNotNull(confirmErrorInfo(problem, emptyList(), Currency.USD.toGem(), asset.id.toIdentifier(), asset.id.toIdentifier())))
        val sheet = requireNotNull(viewModel.presentedErrorSheet.value)
        val offered = sheet.sheet.action as GemInfoAction.Acquire
        requireNotNull(sheet.onAction).invoke(offered)

        assertEquals(AcquireAssetRequest(asset = asset, acquire = offered.acquire), viewModel.acquireRequest.value)
        viewModel.dismissAcquire()
        assertNull(viewModel.acquireRequest.value)
    }

    @Test
    fun eachAcquireOptionOpensItsFlowForTheAsset() {
        val request = AcquireAssetRequest(
            asset = asset,
            acquire = GemAcquireAsset(
                options = listOf(GemAcquireOption.BUY, GemAcquireOption.SWAP, GemAcquireOption.RECEIVE),
                buyAmount = 25,
                swapPair = GemSwapPairSelection(payAssetId = usdt.toIdentifier(), receiveAssetId = asset.id.toIdentifier()),
            ),
        )

        assertEquals(
            listOf(GetAssetAction.Buy(25), GetAssetAction.Swap(usdt), GetAssetAction.Receive),
            request.acquire.options.map(request::action),
        )
    }

    @Test
    fun aTapRightAfterAFeePickNeverSendsTheOldFee() = runTest(dispatcher) {
        val viewModel = confirm.viewModel()
        confirm.confirmation.answer = { awaitCancellation() }

        viewModel.changeFee(fastFee)
        viewModel.confirm(1u) { _, _ -> fail("the picked fee is not loaded yet") }

        assertEquals(0, confirm.confirmation.calls.count { it is Call.PrepareSubmit })
    }

    @Test
    fun aTapSendsTheRevisionItsButtonWasDrawnWith() = runTest(dispatcher) {
        val viewModel = confirm.viewModel()
        confirm.confirmation.isSubmitPrepared = false

        viewModel.refresh()
        advanceUntilIdle()
        viewModel.confirm(1u) { _, _ -> fail("the drawn revision is no longer current") }

        assertEquals(2uL, viewModel.snapshot.value?.revision)
        assertEquals(Call.PrepareSubmit(1u), confirm.confirmation.calls.last())
    }

    @Test
    fun aTapCoreRefusesAsksForNoAuthentication() = runTest(dispatcher) {
        confirm.confirmation.isSubmitPrepared = false
        val viewModel = confirm.viewModel()

        viewModel.confirm(1u) { _, _ -> fail("a refused tap asks for no authentication") }

        assertEquals(Call.PrepareSubmit(1u), confirm.confirmation.calls.last())
    }

    @Test
    fun aCancelledAuthenticationCancelsTheSend() = runTest(dispatcher) {
        val viewModel = confirm.viewModel()

        viewModel.confirm(1u) { onCancel, _ ->
            assertEquals(true, viewModel.snapshot.value?.isSending)
            onCancel()
        }

        assertEquals(listOf(Call.PrepareSubmit(1u), Call.CancelSubmit), confirm.confirmation.calls.takeLast(2))
        assertEquals(false, viewModel.snapshot.value?.isSending)
    }

    @Test
    fun aFailedSendShowsItsErrorAndSendsAgainWithoutReloading() = runTest(dispatcher) {
        confirm.confirmation.send = { GemSubmitOutcome.Failed(GemConfirmException.Broadcast("rejected")) }
        val viewModel = confirm.viewModel()

        repeat(2) {
            viewModel.confirm(1u) { _, onSuccess -> onSuccess() }
            advanceUntilIdle()

            assertEquals(listOf(Call.PrepareSubmit(1u), Call.Submit), confirm.confirmation.calls.takeLast(2))
            assertEquals(false, viewModel.snapshot.value?.isSending)
            assertNotNull(viewModel.executeErrorText.value)
            assertNull(viewModel.sentTransactionHash.value)
            viewModel.dismissExecuteError()
        }

        assertEquals(2, confirm.confirmation.calls.count { it == Call.Submit })
    }

    @Test
    fun aPartlySentTransactionShowsItsErrorAndIsNotSentAgain() = runTest(dispatcher) {
        confirm.confirmation.send = { GemSubmitOutcome.PartialBroadcast(GemConfirmException.PartialBroadcast(listOf("0xhash"), "rejected")) }
        val viewModel = confirm.viewModel()

        viewModel.confirm(1u) { _, onSuccess -> onSuccess() }
        advanceUntilIdle()
        assertNotNull(viewModel.executeErrorText.value)
        assertNull(viewModel.sentTransactionHash.value)

        viewModel.confirm(1u) { _, _ -> fail("the first transaction is already on the network") }

        assertEquals(1, confirm.confirmation.calls.count { it == Call.Submit })
    }

    @Test
    fun aStartedSendFinishesAfterTheUserLeaves() = runTest(dispatcher) {
        val broadcast = CompletableDeferred<GemSubmitOutcome>()
        confirm.confirmation.send = { broadcast.await() }
        val viewModel = confirm.viewModel()
        viewModel.confirm(1u) { _, onSuccess -> onSuccess() }

        viewModel.viewModelScope.cancel()
        broadcast.complete(GemSubmitOutcome.Done(GemSubmitResult(transactionId = "0xhash", message = null)))
        advanceUntilIdle()

        assertEquals("0xhash", viewModel.sentTransactionHash.value)
    }

    @Test
    fun aRequestIsNotRejectedWhileItsTransactionIsSending() = runTest(dispatcher) {
        val broadcast = CompletableDeferred<GemSubmitOutcome>()
        confirm.confirmation.send = { broadcast.await() }
        val viewModel = confirm.viewModel()
        viewModel.confirm(1u) { _, onSuccess -> onSuccess() }
        advanceUntilIdle()

        viewModel.onReject { fail("a payment that is sending is not refused") }

        broadcast.complete(GemSubmitOutcome.Done(GemSubmitResult(transactionId = "0xhash", message = null)))
        advanceUntilIdle()

        viewModel.onReject { fail("a sent payment is not refused before its dapp is answered") }
    }

    @Test
    fun aRequestIsRejectedBeforeItsTransactionIsSentAndAfterItFails() = runTest(dispatcher) {
        confirm.confirmation.send = { GemSubmitOutcome.Failed(GemConfirmException.Broadcast("rejected")) }
        val viewModel = confirm.viewModel()
        var rejections = 0

        viewModel.onReject { rejections++ }
        viewModel.confirm(1u) { _, onSuccess -> onSuccess() }
        advanceUntilIdle()
        viewModel.onReject { rejections++ }

        assertEquals(2, rejections)
    }

    @Test
    fun aCancelledSignerShowsNoError() = runTest(dispatcher) {
        confirm.confirmation.send = { GemSubmitOutcome.Cancelled }
        val viewModel = confirm.viewModel()

        viewModel.confirm(1u) { _, onSuccess -> onSuccess() }
        advanceUntilIdle()

        assertNull(viewModel.executeErrorText.value)
        assertEquals(false, viewModel.snapshot.value?.isSending)
    }

    @Test
    fun aConfirmedOrderShowsItsToastOnWhicheverScreenTheUserLandsOn() = runTest(dispatcher) {
        val result = GemSubmitResult(
            transactionId = "0xhash",
            message = GemSubmitMessage.Confirmed(GemLocalizedText.PerpetualConfirmed(GemPerpetualConfirmedAction.Open(PerpetualDirection.LONG))),
        )
        confirm.confirmation.send = { GemSubmitOutcome.Done(result) }
        val viewModel = confirm.viewModel()

        viewModel.confirm(1u) { _, onSuccess -> onSuccess() }
        advanceUntilIdle()

        assertEquals("0xhash", viewModel.sentTransactionHash.value)
        val toast = confirm.toastPresenter.toastEvents.first()
        assertEquals(R.string.perpetual_open_direction.toString(), toast.title)
        assertEquals(R.drawable.ic_check_circle, toast.image)
    }
}
