package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.AcquireAssetRequest
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockGemAssetBalance
import com.gemwallet.android.testkit.mockGemConfirmFee
import com.gemwallet.android.testkit.mockGemConfirmHeader
import com.gemwallet.android.testkit.mockGemConfirmLoad
import com.gemwallet.android.testkit.mockGemConfirmLoadOptions
import com.gemwallet.android.testkit.mockGemConfirmMetadata
import com.gemwallet.android.testkit.mockGemConfirmScreen
import com.gemwallet.android.testkit.mockGemConfirmSimulationState
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.ui.R
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.Currency
import com.wallet.core.primitives.FeePriority
import io.mockk.coEvery
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemAcquireAsset
import uniffi.gemstone.GemAcquireAssetFlow
import uniffi.gemstone.GemConfirmException
import uniffi.gemstone.GemConfirmLoad
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemConfirmation
import uniffi.gemstone.GemInfoAction
import uniffi.gemstone.GemInfoTitle
import uniffi.gemstone.GemRecipient
import uniffi.gemstone.GemSwapPairSelection
import uniffi.gemstone.GemTransferAmountResult
import uniffi.gemstone.TransactionInputType
import uniffi.gemstone.confirmErrorInfo
import uniffi.gemstone.feeAmount
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class ConfirmTransferViewModelNetworkFeeSheetTest {
    private val testDispatcher = UnconfinedTestDispatcher()
    private val asset = mockAsset(id = mockAssetId(chain = Chain.Solana), name = "Solana", symbol = "SOL", decimals = 9u)
    private val payAsset = mockAsset(id = mockAssetId(chain = Chain.Solana, tokenId = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"), name = "USD Coin", symbol = "USDC", decimals = 6u, type = AssetType.SPL)
    private val account = mockAccount(chain = Chain.Solana)
    private val confirmation = mockk<GemConfirmation> {
        every { rowContents(any()) } returns emptyList()
        every { networkFeeScreen(any()) } returns null
    }.stubViewState()

    @get:Rule
    val confirm = ConfirmTransferRule(testDispatcher, account)

    @Test
    fun networkFeeSheetShowsOncePerErrorAndStaysDismissed() = runTest(testDispatcher) {
        val viewModel = viewModel()
        advanceUntilIdle()

        assertEquals(GemConfirmPhase.FAILED, viewModel.screen.value.phase)
        assertNotNull(viewModel.presentedErrorSheet.value)

        viewModel.dismissErrorSheet()
        advanceUntilIdle()

        assertEquals(GemConfirmPhase.FAILED, viewModel.screen.value.phase)
        assertNull(viewModel.presentedErrorSheet.value)

        viewModel.load()
        advanceUntilIdle()

        assertNotNull(viewModel.presentedErrorSheet.value)
    }

    @Test
    fun refreshThatFindsTheSameProblemKeepsTheSheetAsTheUserLeftIt() = runTest(testDispatcher) {
        val problem = GemConfirmException.InsufficientNetworkFee(asset = asset.toGem(), requirement = null)
        val viewModel = viewModel {
            mockGemConfirmLoad(
                transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = "recipient"), value = BigInteger.ONE),
                sender = mockAccount(chain = asset.id.chain).toGem(),
                feeAsset = asset.toGem(),
                metadata = mockGemConfirmMetadata(assetBalance = mockGemAssetBalance(assetId = asset.id.toIdentifier(), isActive = true), feeAssetBalance = mockGemAssetBalance(assetId = asset.id.toIdentifier(), isActive = true)),
                simulation = mockGemConfirmSimulationState(chain = asset.id.chain.string),
                fee = mockGemConfirmFee(
                    value = BigInteger.ONE,
                    formatted = feeAmount(mockAsset(id = mockAssetId(chain = Chain.Ethereum), name = "Ethereum", symbol = "ETH", decimals = 18u).toGem(), BigInteger.ONE, null, Currency.USD.toGem()),
                    selectedPriority = FeePriority.Normal.toGem(),
                    amount = GemTransferAmountResult.Error(problem),
                ),
            )
        }
        advanceUntilIdle()

        assertEquals(GemConfirmPhase.READY, viewModel.screen.value.phase)
        assertNotNull(viewModel.presentedErrorSheet.value)

        viewModel.load()
        advanceUntilIdle()

        assertNotNull(viewModel.presentedErrorSheet.value)

        viewModel.dismissErrorSheet()
        viewModel.load()
        advanceUntilIdle()

        assertEquals(GemConfirmPhase.READY, viewModel.screen.value.phase)
        assertNull(viewModel.presentedErrorSheet.value)
    }

    @Test
    fun maliciousRecipientOpensItsSheet() = runTest(testDispatcher) {
        val viewModel = viewModel { throw GemConfirmException.ScanMalicious() }
        advanceUntilIdle()

        assertEquals(GemConfirmPhase.FAILED, viewModel.screen.value.phase)
        assertEquals(GemInfoTitle.MaliciousTransaction, viewModel.presentedErrorSheet.value?.sheet?.title)
    }

    @Test
    fun loadErrorCarriesItsTextAndInfoSheet() = runTest(testDispatcher) {
        val viewModel = viewModel()
        advanceUntilIdle()

        val error = requireNotNull(viewModel.loadError.value)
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

    private fun viewModel(load: () -> GemConfirmLoad = { throw GemConfirmException.InsufficientNetworkFee(asset = asset.toGem(), requirement = null) }): ConfirmTransferViewModel {
        val transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = "recipient"), value = BigInteger.TEN)
        every { confirmation.errorInfo(any()) } answers { confirmErrorInfo(firstArg(), emptyList(), Currency.USD.toGem(), asset.id.toIdentifier(), asset.id.toIdentifier()) }
        every { confirm.confirmService.confirmation(any(), transfer, any()) } returns confirmation
        every { confirmation.screen() } returns mockGemConfirmScreen()
        every { confirmation.loadOptions() } returns mockGemConfirmLoadOptions()
        every { confirmation.header(any()) } returns mockGemConfirmHeader()
        coEvery { confirmation.state() } returns
            mockGemConfirmLoad(
                transfer = mockGemTransferData(inputType = TransactionInputType.Transfer(asset.toGem()), recipient = GemRecipient(address = "recipient"), value = BigInteger.ONE),
                sender = mockAccount(chain = asset.id.chain).toGem(),
                feeAsset = asset.toGem(),
                metadata = mockGemConfirmMetadata(assetBalance = mockGemAssetBalance(assetId = asset.id.toIdentifier(), isActive = true), feeAssetBalance = mockGemAssetBalance(assetId = asset.id.toIdentifier(), isActive = true)),
                simulation = mockGemConfirmSimulationState(chain = asset.id.chain.string),
            )
        coEvery { confirmation.load(any()) } answers { load() }
        return confirm.viewModel(transfer)
    }
}
