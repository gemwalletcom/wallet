package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.features.transfer.viewmodels.confirm.ScriptedConfirmation.Call
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.AcquireAssetRequest
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import com.gemwallet.android.testkit.mockGemConfirmViewState
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.ui.R
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.Currency
import io.mockk.every
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemAcquireAsset
import uniffi.gemstone.GemAcquireAssetFlow
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmException
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemConfirmSection
import uniffi.gemstone.GemInfoAction
import uniffi.gemstone.GemRecipient
import uniffi.gemstone.GemSwapPairSelection
import uniffi.gemstone.TransactionInputType
import uniffi.gemstone.confirmErrorInfo
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelNetworkFeeSheetTest {
    private val testDispatcher = UnconfinedTestDispatcher()
    private val asset = mockAsset(id = mockAssetId(chain = Chain.Solana), name = "Solana", symbol = "SOL", decimals = 9u)
    private val payAsset = mockAsset(id = mockAssetId(chain = Chain.Solana, tokenId = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"), name = "USD Coin", symbol = "USDC", decimals = 6u, type = AssetType.SPL)
    private val account = mockAccount(chain = Chain.Solana)
    private val problem = GemConfirmException.InsufficientNetworkFee(asset = asset.toGem(), requirement = null)
    private val info = confirmErrorInfo(problem, emptyList(), Currency.USD.toGem(), asset.id.toIdentifier(), asset.id.toIdentifier())
    private val failed = mockGemConfirmSnapshot(
        phase = GemConfirmPhase.FAILED,
        action = GemConfirmAction.LOAD,
        viewState = mockGemConfirmViewState(sections = listOf(GemConfirmSection.Header, GemConfirmSection.Error(problem, info)), sheet = info),
    )
    private val scripted = ScriptedConfirmation { call ->
        when (call) {
            is Call.Load -> failed.copy(revision = call.revision)
            is Call.SheetShown -> current.copy(viewState = current.viewState.copy(sheet = null))
            Call.Reload -> nextRevision()
            else -> null
        }
    }

    @get:Rule
    val confirm = ConfirmTransferRule(testDispatcher, account)

    @Test
    fun aSheetCoreSendsStaysDismissedUntilCoreSendsItAgain() = runTest(testDispatcher) {
        val viewModel = viewModel()
        advanceUntilIdle()

        assertNotNull(viewModel.presentedErrorSheet.value)

        viewModel.dismissErrorSheet()
        advanceUntilIdle()

        assertNull(viewModel.presentedErrorSheet.value)

        viewModel.confirm { _, _ -> fail("a failed load retries without authentication") }
        advanceUntilIdle()

        assertEquals(1, scripted.count<Call.Reload>())
        assertNotNull(viewModel.presentedErrorSheet.value)
    }

    @Test
    fun aDismissedSheetStaysClosedOnTimerTicks() = runTest(testDispatcher) {
        val viewModel = viewModel()
        advanceUntilIdle()
        viewModel.dismissErrorSheet()

        repeat(3) {
            viewModel.refresh()
            advanceUntilIdle()
        }

        assertNull(viewModel.presentedErrorSheet.value)
        assertEquals(3, scripted.count<Call.Refresh>())
        assertEquals(1, scripted.count<Call.SheetShown>())
    }

    @Test
    fun loadErrorCarriesItsTextAndInfoSheet() = runTest(testDispatcher) {
        val viewModel = viewModel()
        advanceUntilIdle()

        val error = viewModel.loadError(viewModel.sections.value.filterIsInstance<GemConfirmSection.Error>().single())
        assertEquals(R.string.transfer_insufficient_network_fee_balance.toString(), error.text)
        viewModel.showErrorSheet(requireNotNull(error.sheet))
        assertTrue(viewModel.presentedErrorSheet.value?.sheet?.action is GemInfoAction.Acquire)

        val acquire = GemAcquireAsset(GemAcquireAssetFlow.FIAT, emptyList(), 10, GemSwapPairSelection(payAssetId = payAsset.id.toIdentifier(), receiveAssetId = asset.id.toIdentifier()))
        viewModel.acquire(asset, acquire)
        assertEquals(AcquireAssetRequest(asset = asset, acquire = acquire), viewModel.acquireRequest.value)
        assertEquals(payAsset.id, viewModel.acquireRequest.value?.swapPayAssetId)
        viewModel.dismissAcquire()
        assertEquals(null, viewModel.acquireRequest.value)
    }

    private fun viewModel(): ConfirmTransferViewModel {
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = "recipient"), value = BigInteger.TEN)
        every { confirm.confirmService.confirmation(any(), transfer, any(), any()) } returns scripted
        return confirm.viewModel(transfer)
    }
}
