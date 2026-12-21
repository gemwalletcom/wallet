package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.features.transfer.viewmodels.confirm.ScriptedConfirmation.Call
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockGemConfirmHeader
import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import com.gemwallet.android.testkit.mockGemConfirmViewState
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockGemValueHeader
import com.gemwallet.android.testkit.mockPaymentInvoice
import com.gemwallet.android.testkit.mockPaymentMerchant
import com.gemwallet.android.testkit.mockPaymentQuote
import com.gemwallet.android.testkit.mockTransferDataExtra
import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.TransactionType
import io.mockk.every
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemConfirmRowContent
import uniffi.gemstone.GemConfirmRowLink
import uniffi.gemstone.GemConfirmSection
import uniffi.gemstone.GemConfirmSnapshot
import uniffi.gemstone.GemListRowTitle
import uniffi.gemstone.GemLocalizedText
import uniffi.gemstone.GemRecipient
import uniffi.gemstone.GemTransactionHeader
import uniffi.gemstone.GemTransferData
import uniffi.gemstone.PaymentLink
import uniffi.gemstone.TransactionInputType
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelPaymentAssetTest {

    private val testDispatcher = UnconfinedTestDispatcher()
    private val ethereum = mockAsset(id = mockAssetId(chain = Chain.Ethereum), name = "Ethereum", symbol = "ETH", decimals = 18u)
    private val usdt = mockAsset(id = mockAssetId(chain = Chain.Ethereum, tokenId = "0xdac17f958d2ee523a2206206994597c13d831ec7"), name = "Tether", symbol = "USDT", decimals = 6u, type = AssetType.ERC20)
    private val account = mockAccount(chain = Chain.Ethereum)
    private lateinit var scripted: ScriptedConfirmation

    @get:Rule
    val confirm = ConfirmTransferRule(testDispatcher, account)

    @Test
    fun thePaymentAssetRowOffersTheAssetsCorePicked() = runTest(testDispatcher) {
        val row = GemConfirmRowContent.PaymentAsset(title = GemListRowTitle.PAY_WITH, symbol = ethereum.symbol, link = GemConfirmRowLink.ENABLED, assetIds = listOf(ethereum.id.toIdentifier(), usdt.id.toIdentifier()))
        val viewModel = viewModel(payment(ethereum)) { call ->
            when (call) {
                is Call.Load -> loaded(ethereum, call.revision).copy(viewState = mockGemConfirmViewState(sections = listOf(GemConfirmSection.Header, GemConfirmSection.Details(listOf(row)))))
                else -> null
            }
        }

        assertEquals(GemConfirmSection.Details(listOf(row)), viewModel.sections.first { it.size > 1 }.last())
    }

    @Test
    fun changingTheAssetSelectsItAndTheHeaderFollowsTheSnapshot() = runTest(testDispatcher) {
        val viewModel = viewModel(payment(ethereum)) { call ->
            when (call) {
                is Call.Load -> if (call.revision == 1uL) loaded(ethereum, call.revision) else loaded(usdt, call.revision)
                is Call.SelectPaymentAsset -> nextRevision()
                else -> null
            }
        }
        assertEquals(header(ethereum), viewModel.awaitHeader())

        viewModel.changePaymentAsset(usdt.id)
        advanceUntilIdle()

        assertEquals(listOf(Call.SelectPaymentAsset(usdt.id.toIdentifier())), scripted.calls.filterIsInstance<Call.SelectPaymentAsset>())
        assertEquals(2, scripted.count<Call.Load>())
        assertEquals(header(usdt), viewModel.header.value)
    }

    @Test
    fun returningToTheSameTransferKeepsTheSelectedPaymentAsset() = runTest(testDispatcher) {
        val transfer = payment(ethereum)
        val viewModel = viewModel(transfer) { call ->
            when (call) {
                is Call.Load -> loaded(ethereum, call.revision)
                is Call.SelectPaymentAsset -> nextRevision()
                else -> null
            }
        }
        viewModel.awaitHeader()
        viewModel.changePaymentAsset(usdt.id)
        advanceUntilIdle()
        val before = scripted.calls.size

        viewModel.init(transfer)
        advanceUntilIdle()

        assertEquals(emptyList<Call>(), scripted.calls.drop(before))
    }

    @Test
    fun aNewRevisionWhileALoadRunsStartsItsOwnLoad() = runTest(testDispatcher) {
        val gate = CompletableDeferred<Unit>()
        val viewModel = viewModel(payment(ethereum), onLoad = { revision -> if (revision == 2uL) gate.await() }) { call ->
            when (call) {
                is Call.Load -> if (call.revision == 2uL) loaded(usdt, call.revision) else loaded(ethereum, call.revision)
                is Call.SelectPaymentAsset -> nextRevision()
                else -> null
            }
        }
        viewModel.awaitHeader()

        viewModel.changePaymentAsset(usdt.id)
        advanceUntilIdle()
        viewModel.changePaymentAsset(ethereum.id)
        advanceUntilIdle()

        assertEquals(3, scripted.count<Call.Load>())
        gate.complete(Unit)
        advanceUntilIdle()

        assertEquals(header(ethereum), viewModel.header.value)
        assertEquals(scripted.current, viewModel.snapshot.value)
    }

    private fun payment(asset: Asset) = mockGemTransferData(
        inputType = TransactionInputType.Payment(
            asset = asset.toGem(),
            invoice = mockPaymentInvoice(
                link = PaymentLink.SolanaPay("https://example.com/pay"),
                merchant = mockPaymentMerchant(name = "Merchant", icon = "https://example.com/icon.png"),
                quotes = listOf(ethereum, usdt).map {
                    mockPaymentQuote(id = it.id.toIdentifier(), assetId = it.id.toIdentifier(), value = java.math.BigInteger.ONE)
                },
            ),
            extra = mockTransferDataExtra(
                to = "recipient",
                outputType = uniffi.gemstone.TransferDataOutputType.ENCODED_TRANSACTION,
                outputAction = uniffi.gemstone.TransferDataOutputAction.SEND,
                transactionType = TransactionType.Transfer.toGem(),
            ),
        ),
        recipient = GemRecipient(address = "recipient"),
        value = BigInteger.ONE,
    )

    private fun header(asset: Asset) = mockGemConfirmHeader(header = GemTransactionHeader.Amount(mockGemValueHeader(title = GemLocalizedText.Text(asset.symbol))))

    private fun loaded(asset: Asset, revision: ULong) = mockGemConfirmSnapshot(revision = revision, phase = GemConfirmPhase.READY, action = GemConfirmAction.EXECUTE, transfer = payment(asset), header = header(asset))

    private suspend fun ConfirmTransferViewModel.awaitHeader() = header.first { it != null }

    private fun viewModel(
        transfer: GemTransferData,
        onLoad: suspend (revision: ULong) -> Unit = {},
        answer: ScriptedConfirmation.(Call) -> GemConfirmSnapshot?,
    ): ConfirmTransferViewModel {
        scripted = ScriptedConfirmation(current = mockGemConfirmSnapshot(revision = 1u, phase = GemConfirmPhase.LOADING, transfer = transfer), onLoad = onLoad, answer = answer)
        every { confirm.confirmService.confirmation(any(), any(), any(), any()) } returns scripted
        return confirm.viewModel(transfer)
    }
}
