package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.features.transfer.viewmodels.confirm.ScriptedConfirmation.Call
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import com.gemwallet.android.testkit.mockGemTransferData
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import io.mockk.every
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemRecipient
import uniffi.gemstone.TransactionInputType
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelFeeAssetTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val ethereum = mockAsset(id = mockAssetId(chain = Chain.Ethereum), name = "Ethereum", symbol = "ETH", decimals = 18u)
    private val usdt = mockAsset(id = mockAssetId(chain = Chain.Ethereum, tokenId = "0xdac17f958d2ee523a2206206994597c13d831ec7"), name = "Tether", symbol = "USDT", decimals = 6u, type = AssetType.ERC20)
    private val account = mockAccount(chain = Chain.Ethereum)
    private val scripted = ScriptedConfirmation { call ->
        when (call) {
            is Call.Load -> mockGemConfirmSnapshot(revision = call.revision, phase = GemConfirmPhase.READY, action = GemConfirmAction.EXECUTE)
            is Call.SelectFeeAsset -> nextRevision()
            else -> null
        }
    }

    @get:Rule
    val confirm = ConfirmTransferRule(testDispatcher, account)

    @Test
    fun changingTheFeeAssetSelectsItAndLoadsTheNewRevision() = runTest(testDispatcher) {
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(ethereum.toGem()), recipient = GemRecipient(address = "recipient"), value = BigInteger.ONE)
        every { confirm.confirmService.confirmation(any(), any(), any(), any()) } returns scripted
        val viewModel = confirm.viewModel(transfer)
        advanceUntilIdle()

        viewModel.changeFeeAsset(usdt.id)
        advanceUntilIdle()

        assertEquals(
            listOf(Call.Preload(1u), Call.Load(1u), Call.SelectFeeAsset(usdt.id.toIdentifier()), Call.Preload(2u), Call.Load(2u)),
            scripted.calls,
        )
    }
}
