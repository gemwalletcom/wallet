package com.gemwallet.android.features.transfer.viewmodels.confirm

import androidx.lifecycle.SavedStateHandle
import com.gemwallet.android.domains.confirm.pack
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.features.transfer.viewmodels.confirm.ScriptedConfirmation.Call
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockWallet
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.FeePriority
import com.wallet.core.primitives.WalletId
import io.mockk.every
import io.mockk.verify
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemButtonState
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmFeeSelection
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemRecipient
import uniffi.gemstone.TransactionInputType
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelRequestTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val asset = mockAsset(id = mockAssetId(chain = Chain.Ethereum), name = "Ethereum", symbol = "ETH", decimals = 18u)
    private val account = mockAccount(chain = Chain.Ethereum)
    private val failed = mockGemConfirmSnapshot(revision = 1u, phase = GemConfirmPhase.FAILED, action = GemConfirmAction.LOAD)
    private val scripted = ScriptedConfirmation { call ->
        when (call) {
            is Call.Load -> failed.copy(revision = call.revision)
            is Call.SelectFee -> nextRevision()
            else -> null
        }
    }

    @get:Rule
    val confirm = ConfirmTransferRule(testDispatcher, account)

    @Test
    fun malformedParamsNeverBecomeARequest() = runTest(testDispatcher) {
        val handle = SavedStateHandle(mapOf(RouteArgument.Params.key to "not a packed payload"))
        val viewModel = viewModel(handle)

        assertNull(viewModel.title.first())
        assertNull(viewModel.snapshot.value)
        assertEquals(GemButtonState.LOADING, viewModel.button.value.state)
        verify(exactly = 0) { confirm.confirmService.confirmation(any(), any(), any(), any()) }
    }

    @Test
    fun aLargePayloadIsDecodedIntoTheRequest() = runTest(testDispatcher) {
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = account.address, memo = "m".repeat(64 * 1024)), value = BigInteger.ONE)
        val handle = SavedStateHandle(mapOf(RouteArgument.Params.key to requireNotNull(transfer.pack())))
        viewModel(handle)
        advanceUntilIdle()

        verify(exactly = 1) { confirm.confirmService.confirmation(any(), transfer, any(), any()) }
    }

    @Test
    fun theLatestParamsReplaceTheEarlierOnes() = runTest(testDispatcher) {
        val first = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = account.address, memo = "first"), value = BigInteger.ONE)
        val second = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = account.address, memo = "second"), value = BigInteger.ONE)
        val handle = SavedStateHandle(mapOf(RouteArgument.Params.key to requireNotNull(first.pack())))
        viewModel(handle)
        advanceUntilIdle()
        verify { confirm.confirmService.confirmation(any(), first, any(), any()) }

        handle[RouteArgument.Params.key] = requireNotNull(second.pack())
        advanceUntilIdle()

        verify { confirm.confirmService.confirmation(any(), second, any(), any()) }
    }

    @Test
    fun aRequestForAnotherWalletIsConfirmedForThatWallet() = runTest(testDispatcher) {
        val current = mockWallet(accounts = listOf(account))
        val connected = mockWallet(id = WalletId("wallet-2"), name = "Connected", accounts = listOf(mockAccount(chain = Chain.Ethereum, address = "0xconnected")))
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = account.address, memo = "connected"), value = BigInteger.ONE)
        val viewModel = viewModel(SavedStateHandle())

        viewModel.init(transfer, wallet = connected)
        advanceUntilIdle()

        verify(exactly = 1) { confirm.confirmService.confirmation(connected.toGem(), transfer, any(), any()) }
        verify(exactly = 0) { confirm.confirmService.confirmation(current.toGem(), any(), any(), any()) }
    }

    @Test
    fun initForTheSameTransferKeepsTheConfirmationAndItsChosenFee() = runTest(testDispatcher) {
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = account.address, memo = "fee"), value = BigInteger.ONE)
        val viewModel = viewModel(SavedStateHandle())
        viewModel.init(transfer)
        advanceUntilIdle()
        viewModel.changeFeePriority(FeePriority.Fast)
        advanceUntilIdle()

        viewModel.init(transfer)
        advanceUntilIdle()

        verify(exactly = 1) { confirm.confirmService.confirmation(any(), transfer, any(), any()) }
        assertEquals(listOf(Call.SelectFee(GemConfirmFeeSelection.Priority(FeePriority.Fast.toGem()))), scripted.calls.filterIsInstance<Call.SelectFee>())
        assertEquals(2, scripted.count<Call.Load>())
    }

    @Test
    fun initForTheSameTransferLeavesTheScreenItsLoadReached() = runTest(testDispatcher) {
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = account.address, memo = "reinit"), value = BigInteger.ONE)
        val viewModel = viewModel(SavedStateHandle())
        viewModel.init(transfer)
        advanceUntilIdle()
        assertEquals(failed, viewModel.snapshot.value)

        viewModel.init(transfer)
        advanceUntilIdle()

        assertEquals(failed, viewModel.snapshot.value)
        assertEquals(1, scripted.count<Call.Load>())
    }

    private fun viewModel(handle: SavedStateHandle): ConfirmTransferViewModel {
        every { confirm.confirmService.confirmation(any(), any(), any(), any()) } returns scripted
        return confirm.viewModel(handle)
    }
}
