package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.ext.toGem
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockGemConfirmFeeRow
import com.gemwallet.android.testkit.mockGemConfirmHeader
import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import com.gemwallet.android.testkit.mockGemConfirmViewState
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockGemValueHeader
import com.wallet.core.primitives.Chain
import io.mockk.every
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemConfirmFeeValue
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemLocalizedText
import uniffi.gemstone.GemRecipient
import uniffi.gemstone.GemTransactionHeader
import uniffi.gemstone.TransactionInputType
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelHeaderTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val asset = mockAsset()
    private val account = mockAccount(chain = Chain.Bitcoin)

    @get:Rule
    val confirm = ConfirmTransferRule(testDispatcher, account)

    @Test
    fun theHeadShowsWhatCoreComposedWhileTheFeeIsStillLoading() = runTest(testDispatcher) {
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = "recipient"), value = BigInteger.valueOf(150_000))
        val header = mockGemConfirmHeader(header = GemTransactionHeader.Amount(mockGemValueHeader(title = GemLocalizedText.Text(asset.symbol))))
        val scripted = ScriptedConfirmation(
            current = mockGemConfirmSnapshot(
                revision = 1u,
                phase = GemConfirmPhase.LOADING,
                transfer = transfer,
                header = header,
                viewState = mockGemConfirmViewState(feeRow = mockGemConfirmFeeRow(value = GemConfirmFeeValue.Loading)),
            ),
            onLoad = { awaitCancellation() },
        )
        every { confirm.confirmService.confirmation(any(), transfer, any(), any()) } returns scripted
        val viewModel = confirm.viewModel(transfer)

        assertEquals(header, viewModel.header.first { it != null })
        assertEquals(GemConfirmFeeValue.Loading, viewModel.feeRow.first { it != null }?.value)
    }
}
