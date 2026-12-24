package com.gemwallet.android.features.swap.viewmodels

import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.snapshots.Snapshot
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.session.cases.GetCurrentWalletId
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.data.services.store.queries.AssetQuery
import com.gemwallet.android.domains.swap.SwapItemType
import com.gemwallet.android.ext.GemConstants
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockAccount
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetData
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockBalance
import com.gemwallet.android.testkit.mockGemRecipient
import com.gemwallet.android.testkit.mockGemSwapSession
import com.gemwallet.android.testkit.mockGemTransferData
import com.gemwallet.android.testkit.mockPrice
import com.gemwallet.android.testkit.mockSession
import com.gemwallet.android.testkit.mockSwapData
import com.gemwallet.android.testkit.mockSwapQuote
import com.gemwallet.android.testkit.mockSwapperProviderData
import com.gemwallet.android.testkit.mockSwapperProviderType
import com.gemwallet.android.testkit.mockSwapperQuote
import com.gemwallet.android.testkit.mockSwapperQuoteAsset
import com.gemwallet.android.testkit.mockSwapperQuoteRequest
import com.gemwallet.android.testkit.mockWallet
import com.gemwallet.android.testkit.mockWalletId
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.infoSheet
import com.gemwallet.android.ui.localization.stringRes
import com.gemwallet.android.ui.models.ButtonState
import com.gemwallet.android.ui.models.buttonState
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.Currency
import io.mockk.clearMocks
import io.mockk.coEvery
import io.mockk.coVerify
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.job
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemInfoTopic
import uniffi.gemstone.GemSwapButtonAction
import uniffi.gemstone.GemSwapErrorDisplay
import uniffi.gemstone.GemSwapPairSuggestion
import uniffi.gemstone.GemSwapProviderAnswer
import uniffi.gemstone.GemSwapQuoteInput
import uniffi.gemstone.GemSwapQuoteProviders
import uniffi.gemstone.GemSwapQuoteServiceInterface
import uniffi.gemstone.GemSwapQuotesState
import uniffi.gemstone.GemSwapRequest
import uniffi.gemstone.InternalException
import uniffi.gemstone.SwapProvider
import uniffi.gemstone.SwapperException
import uniffi.gemstone.SwapperQuote
import uniffi.gemstone.TransactionInputType
import java.math.BigInteger

@OptIn(ExperimentalCoroutinesApi::class)
class SwapViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(testDispatcher)

    private val solAsset = mockAsset(id = mockAssetId(chain = Chain.Solana), name = "Solana", symbol = "SOL", decimals = 9u)
    private val usdcAsset = mockAsset(id = mockAssetId(chain = Chain.Solana, tokenId = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"), name = "USD Coin", symbol = "USDC", decimals = 6u, type = AssetType.SPL)
    private val solInfo = mockAssetData(
        account = mockAccount(chain = Chain.Solana),
        asset = solAsset,
        balance = mockBalance(available = BigInteger("1000000000")),
    )
    private val usdcInfo = mockAssetData(account = mockAccount(chain = Chain.Solana), asset = usdcAsset)

    private val getSession = mockk<GetSession>(relaxed = true) {
        every { this@mockk() } returns MutableStateFlow(null)
    }
    private val walletId = mockWalletId()
    private val getCurrentWalletId = mockk<GetCurrentWalletId> {
        every { this@mockk() } returns flowOf(walletId)
    }
    private val assetQuery = mockk<AssetQuery>(relaxed = true) {
        every { this@mockk(walletId.id, solAsset.id) } returns flowOf(solInfo)
        every { this@mockk(walletId.id, usdcAsset.id) } returns flowOf(usdcInfo)
    }
    private val quoteAnswers = Channel<Result<List<SwapperQuote>>>(Channel.UNLIMITED)
    private var quoted = emptyList<SwapperQuote>()
    private val swapQuoteService = mockk<GemSwapQuoteServiceInterface>(relaxed = true) {
        coEvery { quoteProviders(any()) } coAnswers {
            quoted = quoteAnswers.receive().getOrThrow()
            GemSwapQuoteProviders(request = mockSwapperQuoteRequest(), providers = quoted.map { it.data.provider.id })
        }
        coEvery { quote(any(), any()) } coAnswers {
            val provider = secondArg<SwapProvider>()
            quoted.firstOrNull { it.data.provider.id == provider }
                ?.let { GemSwapProviderAnswer.Quote(provider = provider, quote = it, leavesNoDust = false) }
                ?: GemSwapProviderAnswer.Failed(provider = provider, error = SwapperException.NoQuoteAvailable())
        }
        every { unavailableTopic() } returns null
        every { slippageBps() } returns null
        coEvery { suggestPair(any(), any()) } returns null
        every { newSession() } answers { mockGemSwapSession() }
        every { getCurrency() } returns Currency.USD.toGem()
    }

    private val createdViewModels = mutableListOf<SwapViewModel>()

    @Before
    fun setUp() {
        clearMocks(getSession, assetQuery)
        clearMocks(swapQuoteService, answers = false)
        every { getSession() } returns MutableStateFlow(null)
        every { assetQuery(walletId.id, solAsset.id) } returns flowOf(solInfo)
        every { assetQuery(walletId.id, usdcAsset.id) } returns flowOf(usdcInfo)
    }

    @After
    fun tearDown() = runTest(testDispatcher) {
        createdViewModels.forEach { it.viewModelScope.coroutineContext.job.cancelAndJoin() }
        createdViewModels.clear()
    }

    @Test
    fun `unavailable swap keeps quotes and does not prepare a transfer`() = runTest(testDispatcher) {
        every { swapQuoteService.unavailableTopic() } returns GemInfoTopic.RegionUnavailable(country = "GB")
        val subject = createViewModel(swapSavedState())
        advanceUntilIdle()
        seedReadyQuote(subject)
        val quote = subject.viewState.value.quote
        assertNull(subject.infoSheet.value)

        subject.swap(subject.shownQuote())
        advanceUntilIdle()

        assertEquals(GemInfoTopic.RegionUnavailable(country = "GB"), subject.infoSheet.value)
        assertEquals(quote, subject.viewState.value.quote)
        assertNull(subject.confirmInput.value)
        coVerify(exactly = 0) { swapQuoteService.transferData(any()) }
    }

    private fun createViewModel(savedStateHandle: SavedStateHandle) = SwapViewModel(
        getCurrentWalletId = getCurrentWalletId,
        assetQuery = assetQuery,
        service = swapQuoteService,
        savedStateHandle = savedStateHandle,
        ioDispatcher = testDispatcher,
    ).also { createdViewModels += it }

    private fun swapSavedState(from: String = solAsset.id.toIdentifier(), to: String? = usdcAsset.id.toIdentifier()) = SavedStateHandle(
        mapOf(
            RouteArgument.FromAssetId.key to from,
            RouteArgument.ToAssetId.key to to,
        ),
    )

    @Test
    fun `the pair is refreshed once, for both legs together`() = runTest(testDispatcher) {
        val wallet = mockWallet(
            accounts = listOf(mockAccount(chain = solAsset.id.chain), mockAccount(chain = usdcAsset.id.chain)),
        )
        every { getSession() } returns MutableStateFlow(mockSession(wallet = wallet))

        createViewModel(swapSavedState())
        advanceUntilIdle()

        coVerify(exactly = 1) { swapQuoteService.refreshPair(listOf(solAsset.id.toIdentifier(), usdcAsset.id.toIdentifier())) }
    }

    @Test
    fun `init keeps an already selected pair and asks for no suggestion`() = runTest(testDispatcher) {
        val savedState = swapSavedState()

        createViewModel(savedState)
        advanceUntilIdle()

        coVerify(exactly = 0) { swapQuoteService.suggestPair(any(), any()) }
        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
        assertEquals(usdcAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.ToAssetId.key))
    }

    @Test
    fun `init applies the suggested pair when the screen opens empty`() = runTest(testDispatcher) {
        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(mockSession(wallet = wallet))
        coEvery { swapQuoteService.suggestPair(null, null) } returns GemSwapPairSuggestion(
            payAssetId = solAsset.id.toIdentifier(),
            receiveAssetId = usdcAsset.id.toIdentifier(),
        )
        val savedState = SavedStateHandle()

        createViewModel(savedState)
        advanceUntilIdle()

        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
        assertEquals(usdcAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.ToAssetId.key))
    }

    @Test
    fun `init asks for a pay asset when only the receive asset is named`() = runTest(testDispatcher) {
        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(mockSession(wallet = wallet))
        coEvery { swapQuoteService.suggestPair(null, usdcAsset.id.toIdentifier()) } returns GemSwapPairSuggestion(
            payAssetId = solAsset.id.toIdentifier(),
            receiveAssetId = usdcAsset.id.toIdentifier(),
        )
        val savedState = SavedStateHandle(mapOf(RouteArgument.ToAssetId.key to usdcAsset.id.toIdentifier()))

        createViewModel(savedState)
        advanceUntilIdle()

        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
        assertEquals(usdcAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.ToAssetId.key))
    }

    @Test
    fun `a picked provider quotes the swap only once the details are confirmed`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        answerQuote(viewModel, listOf(swapperQuote(), swapperQuote(toValue = BigInteger("2400000"), provider = SwapProvider.JUPITER)))
        awaitCondition { viewModel.viewState.value.quote != null }

        viewModel.selectProvider(SwapProvider.JUPITER)
        awaitCondition { viewModel.detailsState.value.quote?.data?.provider?.id == SwapProvider.JUPITER }
        assertEquals(SwapProvider.UNISWAP_V3, viewModel.shownQuote().data.provider.id)

        viewModel.closeDetails()
        awaitCondition { viewModel.detailsState.value.quote?.data?.provider?.id == SwapProvider.UNISWAP_V3 }

        viewModel.selectProvider(SwapProvider.JUPITER)
        viewModel.confirmDetails()
        awaitCondition { viewModel.viewState.value.quote?.data?.provider?.id == SwapProvider.JUPITER }
    }

    @Test
    fun `a typed slippage is saved when the sheet is confirmed`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        viewModel.openSlippage()
        viewModel.onSlippageAuto(false)
        viewModel.onSlippageInput("2")
        viewModel.confirmSlippage()
        advanceUntilIdle()

        coVerify { swapQuoteService.setSlippageBps(200u) }
        assertEquals(200u, viewModel.selectedSlippage.value)
        assertNull(viewModel.slippage.value)
    }

    @Test
    fun `a slippage outside the allowed range is not saved`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        viewModel.openSlippage()
        viewModel.onSlippageAuto(false)
        viewModel.onSlippageInput("25")
        viewModel.confirmSlippage()
        advanceUntilIdle()

        coVerify(exactly = 0) { swapQuoteService.setSlippageBps(any()) }
        assertNull(viewModel.selectedSlippage.value)
    }

    @Test
    fun `closing the slippage sheet drops what was typed`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        viewModel.openSlippage()
        viewModel.onSlippageAuto(false)
        viewModel.onSlippageInput("2")
        viewModel.closeSlippage()
        advanceUntilIdle()

        coVerify(exactly = 0) { swapQuoteService.setSlippageBps(any()) }
        assertNull(viewModel.selectedSlippage.value)
        assertNull(viewModel.slippage.value)
    }

    @Test
    fun `onSelect updates pay asset from empty state`() = runTest(testDispatcher) {
        val savedState = SavedStateHandle()

        val viewModel = createViewModel(savedState)
        advanceUntilIdle()

        viewModel.onSelect(SwapItemType.Pay, solAsset.id)
        advanceUntilIdle()

        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
        assertNull(savedState.get<String?>(RouteArgument.ToAssetId.key))
        assertEquals(solAsset.id, viewModel.payAsset.value?.asset?.id)
    }

    @Test
    fun `onSelect keeps opposite asset when pair differs`() = runTest(testDispatcher) {
        val savedState = swapSavedState()

        val viewModel = createViewModel(savedState)
        advanceUntilIdle()

        viewModel.onSelect(SwapItemType.Receive, usdcAsset.id)
        advanceUntilIdle()

        assertEquals(usdcAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.ToAssetId.key))
        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
    }

    @Test
    fun `selecting receive asset preserves pay amount`() = runTest(testDispatcher) {
        val savedState = swapSavedState(to = null)

        val viewModel = createViewModel(savedState)
        advanceUntilIdle()

        viewModel.payValue.setTextAndPlaceCursorAtEnd("1.5")
        Snapshot.sendApplyNotifications()
        viewModel.onSelect(SwapItemType.Receive, usdcAsset.id)
        advanceUntilIdle()

        assertEquals("1.5", viewModel.payValue.text.toString())
        assertEquals(usdcAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.ToAssetId.key))
        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
    }

    @Test
    fun `receiving the asset being paid with turns the pair around and clears the amount`() = runTest(testDispatcher) {
        val savedState = swapSavedState(to = usdcAsset.id.toIdentifier())

        val viewModel = createViewModel(savedState)
        advanceUntilIdle()

        viewModel.payValue.setTextAndPlaceCursorAtEnd("1")
        Snapshot.sendApplyNotifications()
        viewModel.onSelect(SwapItemType.Receive, solAsset.id)
        advanceUntilIdle()

        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.ToAssetId.key))
        assertEquals(usdcAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
        assertEquals("the amount was typed in the asset that moved to the other side", "", viewModel.payValue.text.toString())
    }

    @Test
    fun `paying with the asset being received turns the pair around`() = runTest(testDispatcher) {
        val savedState = swapSavedState(
            from = usdcAsset.id.toIdentifier(),
            to = solAsset.id.toIdentifier(),
        )

        val viewModel = createViewModel(savedState)
        advanceUntilIdle()

        viewModel.onSelect(SwapItemType.Pay, solAsset.id)
        advanceUntilIdle()

        assertEquals(solAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.FromAssetId.key))
        assertEquals(usdcAsset.id.toIdentifier(), savedState.get<String?>(RouteArgument.ToAssetId.key))
    }

    @Test
    fun `quotes are requested for the typed amount, the pair and the saved slippage`() = runTest(testDispatcher) {
        every { swapQuoteService.slippageBps() } returns 200u
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        viewModel.setRefreshEnabled(true)
        requestQuote(viewModel, "0.5")

        coVerify(exactly = 1) { swapQuoteService.quoteProviders(quoteInput(value = BigInteger("500000000"), slippageBps = 200u)) }
    }

    @Test
    fun `no quotes are requested without an amount`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        viewModel.setRefreshEnabled(true)
        advanceUntilIdle()

        coVerify(exactly = 0) { swapQuoteService.quoteProviders(any()) }
    }

    @Test
    fun `an amount changed during the debounce requests quotes once, for the new amount`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        viewModel.setRefreshEnabled(true)

        viewModel.payValue.setTextAndPlaceCursorAtEnd("0.5")
        Snapshot.sendApplyNotifications()
        advanceTimeBy(GemConstants.swapQuoteDebounce.inWholeMilliseconds / 2)
        requestQuote(viewModel, "0.25")

        coVerify(exactly = 1) { swapQuoteService.quoteProviders(any()) }
        coVerify(exactly = 1) { swapQuoteService.quoteProviders(match { it.request.value == BigInteger("250000000") }) }
    }

    @Test
    fun `an amount changed while quotes load drops the stale request without an error`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        viewModel.setRefreshEnabled(true)

        requestQuote(viewModel, "0.5")
        requestQuote(viewModel, "0.25")

        coVerify(exactly = 2) { swapQuoteService.quoteProviders(any()) }
        assertTrue(viewModel.viewState.value.quotesState is GemSwapQuotesState.Loading)
        assertFalse(viewModel.viewState.value.quotesState is GemSwapQuotesState.Failed)
    }

    @Test
    fun `a quote answered after the amount is cleared is not shown`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        viewModel.setRefreshEnabled(true)

        requestQuote(viewModel, "0.5")
        requestQuote(viewModel, "")
        quoteAnswers.trySend(Result.success(listOf(swapperQuote())))
        advanceUntilIdle()

        assertNull(viewModel.viewState.value.details)
        assertNull(viewModel.viewState.value.receiveAmount)
    }

    @Test
    fun `the same amount in another notation requests no new quotes`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        answerQuote(viewModel)

        viewModel.payValue.setTextAndPlaceCursorAtEnd("1.0")
        Snapshot.sendApplyNotifications()
        advanceTimeBy(GemConstants.swapQuoteDebounce.inWholeMilliseconds * 2)

        coVerify(exactly = 1) { swapQuoteService.quoteProviders(any()) }
        assertEquals(ButtonState.Enabled, viewModel.viewState.value.buttonState.buttonState())
    }

    @Test
    fun `a percentage button requests quotes at once while typing waits for the debounce`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        viewModel.setRefreshEnabled(true)

        viewModel.payValue.setTextAndPlaceCursorAtEnd("0.25")
        Snapshot.sendApplyNotifications()
        runCurrent()
        coVerify(exactly = 0) { swapQuoteService.quoteProviders(any()) }

        viewModel.onSelectPercent(50)
        Snapshot.sendApplyNotifications()
        runCurrent()
        coVerify(exactly = 1) { swapQuoteService.quoteProviders(match { it.request.value == BigInteger("500000000") }) }
    }

    @Test
    fun `picking the receive asset for a typed amount requests quotes at once`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState(to = null))
        advanceUntilIdle()
        viewModel.setRefreshEnabled(true)
        requestQuote(viewModel, "0.5")

        viewModel.onSelect(SwapItemType.Receive, usdcAsset.id)
        runCurrent()

        coVerify(exactly = 1) { swapQuoteService.quoteProviders(quoteInput(value = BigInteger("500000000"), slippageBps = null)) }
    }

    @Test
    fun `a quote is refreshed only after the refresh interval`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        answerQuote(viewModel)

        advanceTimeBy(GemConstants.swapQuoteRefreshInterval.inWholeMilliseconds - 1)
        runCurrent()
        coVerify(exactly = 1) { swapQuoteService.quoteProviders(any()) }

        advanceUntilIdle()
        coVerify(exactly = 2) { swapQuoteService.quoteProviders(any()) }
    }

    @Test
    fun `a quote error schedules no automatic retry`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        failQuote(viewModel, SwapperException.ComputeQuoteException("boom"))

        coVerify(exactly = 1) { swapQuoteService.quoteProviders(any()) }
        assertTrue(viewModel.viewState.value.quotesState is GemSwapQuotesState.Failed)
    }

    @Test
    fun `an unexpected quote error shows an error and offers quote retry`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        failQuote(viewModel, InternalException("panic"))

        val state = viewModel.viewState.value
        assertTrue(state.quotesState is GemSwapQuotesState.Failed)
        assertEquals(GemSwapButtonAction.RetryQuote, state.buttonAction)
    }

    @Test
    fun `automatic refresh stops in background and resumes in foreground`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        answerQuote(viewModel)

        viewModel.setRefreshEnabled(false)
        advanceUntilIdle()
        coVerify(exactly = 1) { swapQuoteService.quoteProviders(any()) }

        viewModel.setRefreshEnabled(true)
        advanceUntilIdle()
        coVerify(exactly = 2) { swapQuoteService.quoteProviders(any()) }
    }

    @Test
    fun `quote retry after a typed amount fails requests quotes at once`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        failQuote(viewModel, SwapperException.ComputeQuoteException("offline"))

        viewModel.onPrimaryAction()
        runCurrent()

        coVerify(exactly = 2) { swapQuoteService.quoteProviders(any()) }
    }

    @Test
    fun `quote retry after a failed refresh and a handed off transfer requests quotes again`() = runTest(testDispatcher) {
        every { getSession() } returns MutableStateFlow(mockSession(wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))))
        coEvery { swapQuoteService.transferData(any()) } throws SwapperException.TransactionException("offline")
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        seedReadyQuote(viewModel)
        viewModel.swap(viewModel.shownQuote()).join()
        runCurrent()
        failQuote(viewModel, SwapperException.ComputeQuoteException("offline"))
        stubBuildConfirmInput()
        viewModel.onPrimaryAction()
        awaitCondition { !viewModel.viewState.value.isTransferLoading && viewModel.viewState.value.buttonAction == GemSwapButtonAction.RetryQuote }
        viewModel.setRefreshEnabled(true)
        runCurrent()

        viewModel.onPrimaryAction()
        advanceUntilIdle()

        coVerify(exactly = 3) { swapQuoteService.quoteProviders(any()) }
    }

    @Test
    fun `a quote refresh in flight when the swap starts does not replace swapping state`() = runTest(testDispatcher) {
        val confirmInputGate = CompletableDeferred<Unit>()
        stubBuildConfirmInput { confirmInputGate.await() }

        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        seedReadyQuote(viewModel)
        assertEquals(ButtonState.Enabled, viewModel.viewState.value.buttonState.buttonState())
        assertFalse(viewModel.viewState.value.quotesState is GemSwapQuotesState.Failed)
        assertEquals(2.5, viewModel.viewState.value.details?.provider?.amount?.value)

        viewModel.setRefreshEnabled(true)
        advanceUntilIdle()
        viewModel.swap(viewModel.shownQuote())
        awaitCondition { viewModel.viewState.value.isTransferLoading }

        quoteAnswers.trySend(Result.success(listOf(swapperQuote(toValue = BigInteger("2600000")))))
        advanceUntilIdle()

        assertTrue(viewModel.viewState.value.isTransferLoading)
        assertEquals(2.5, viewModel.viewState.value.details?.provider?.amount?.value)
        assertNull(viewModel.confirmInput.value)

        confirmInputGate.complete(Unit)
        awaitCondition { viewModel.confirmInput.value != null }
    }

    @Test
    fun `transfer data error keeps quote visible and Swap prepares the transfer again`() = runTest(testDispatcher) {
        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(
            mockSession(wallet = wallet),
        )
        coEvery { swapQuoteService.transferData(any()) } throws SwapperException.NoQuoteAvailable()

        val viewModel = createViewModel(
            swapSavedState(),
        )
        advanceUntilIdle()

        seedReadyQuote(viewModel)
        viewModel.swap(viewModel.shownQuote()).join()
        runCurrent()

        val alert = viewModel.quoteDataError.value
        assertEquals(GemInfoTopic.NoQuote.infoSheet(), alert?.info()?.infoSheet())
        assertFalse(viewModel.viewState.value.quotesState is GemSwapQuotesState.Failed)
        assertEquals(2.5, viewModel.viewState.value.details?.provider?.amount?.value)
        assertEquals(GemSwapButtonAction.Swap, viewModel.viewState.value.buttonAction)

        viewModel.dismissQuoteError()
        viewModel.onPrimaryAction()
        advanceUntilIdle()

        assertEquals(alert, viewModel.quoteDataError.value)
        coVerify(exactly = 2) { swapQuoteService.transferData(any()) }
        coVerify(exactly = 1) { swapQuoteService.quoteProviders(any()) }
    }

    @Test
    fun `an unexpected transfer error releases loading and keeps the Swap button`() = runTest(testDispatcher) {
        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(mockSession(wallet = wallet))
        coEvery { swapQuoteService.transferData(any()) } throws IllegalStateException("unexpected transfer failure")
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        seedReadyQuote(viewModel)
        val quote = viewModel.viewState.value.quote

        viewModel.swap(viewModel.shownQuote()).join()
        runCurrent()

        val state = viewModel.viewState.value
        assertFalse(state.isTransferLoading)
        assertEquals(GemSwapButtonAction.Swap, state.buttonAction)
        assertEquals(ButtonState.Enabled, state.buttonState.buttonState())
        assertEquals(quote, state.quote)
        assertEquals(GemSwapErrorDisplay.Message("unexpected transfer failure"), viewModel.quoteDataError.value)
        assertFalse(state.quotesState is GemSwapQuotesState.Failed)
        assertNull(viewModel.confirmInput.value)
    }

    @Test
    fun `a transfer failure leaves the Swap button tappable and swaps again`() = runTest(testDispatcher) {
        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(
            mockSession(wallet = wallet),
        )
        coEvery { swapQuoteService.transferData(any()) } throws SwapperException.InvalidRoute()

        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        seedReadyQuote(viewModel)
        viewModel.swap(viewModel.shownQuote()).join()
        runCurrent()

        val state = viewModel.viewState.value
        assertNotNull(viewModel.quoteDataError.value)
        assertEquals(R.string.wallet_swap, state.buttonAction.stringRes())
        assertEquals(ButtonState.Enabled, state.buttonState.buttonState())
        assertEquals(2.5, viewModel.viewState.value.details?.provider?.amount?.value)

        coEvery { swapQuoteService.transferData(any()) } returns mockGemTransferData(recipient = mockGemRecipient(address = solInfo.account.address))

        viewModel.onPrimaryAction()
        awaitCondition { viewModel.confirmInput.value != null }

        assertEquals(solInfo.account.address, viewModel.confirmInput.value?.data?.recipient?.address)
    }

    @Test
    fun `quote refresh stays paused after confirm handoff until screen restarts`() = runTest(testDispatcher) {
        val confirmInputGate = CompletableDeferred<Unit>()
        stubBuildConfirmInput { confirmInputGate.await() }

        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        answerQuote(viewModel)

        viewModel.swap(viewModel.shownQuote())
        awaitCondition { viewModel.viewState.value.isTransferLoading }
        confirmInputGate.complete(Unit)
        awaitCondition { viewModel.confirmInput.value != null }
        viewModel.onConfirmOpened()
        awaitCondition { viewModel.viewState.value.buttonState.buttonState() == ButtonState.Enabled && viewModel.viewState.value.quotesState !is GemSwapQuotesState.Failed }
        advanceUntilIdle()
        coVerify(exactly = 1) { swapQuoteService.quoteProviders(any()) }

        viewModel.setRefreshEnabled(false)
        advanceUntilIdle()
        viewModel.setRefreshEnabled(true)
        advanceUntilIdle()
        coVerify(exactly = 2) { swapQuoteService.quoteProviders(any()) }
    }

    @Test
    fun `an automatic quote refresh shows quote loading without the old amount`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        answerQuote(viewModel)
        assertEquals(ButtonState.Enabled, viewModel.viewState.value.buttonState.buttonState())
        assertFalse(viewModel.viewState.value.quotesState is GemSwapQuotesState.Failed)

        advanceUntilIdle()

        assertTrue(viewModel.viewState.value.quotesState is GemSwapQuotesState.Loading)
        assertNull(viewModel.viewState.value.receiveAmount)
    }

    @Test
    fun `confirm input is published while the transfer is still loading`() = runTest(testDispatcher) {
        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(
            mockSession(wallet = wallet),
        )
        val confirmInputGate = CompletableDeferred<Unit>()
        stubBuildConfirmInput { confirmInputGate.await() }

        val viewModel = createViewModel(
            swapSavedState(),
        )
        advanceUntilIdle()

        seedReadyQuote(viewModel)

        viewModel.swap(viewModel.shownQuote())
        awaitCondition { viewModel.viewState.value.isTransferLoading }
        confirmInputGate.complete(Unit)
        awaitCondition { viewModel.confirmInput.value != null }
        assertTrue(viewModel.viewState.value.isTransferLoading)

        viewModel.onConfirmOpened()
        awaitCondition { !viewModel.viewState.value.isTransferLoading }

        assertNull(viewModel.confirmInput.value)
        assertEquals(ButtonState.Enabled, viewModel.viewState.value.buttonState.buttonState())
        assertFalse(viewModel.viewState.value.quotesState is GemSwapQuotesState.Failed)
    }

    @Test
    fun `a transfer prepared for an amount that changed meanwhile opens no confirm`() = runTest(testDispatcher) {
        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(
            mockSession(wallet = wallet),
        )
        val confirmInputGate = CompletableDeferred<Unit>()
        stubBuildConfirmInput { confirmInputGate.await() }

        val viewModel = createViewModel(
            swapSavedState(),
        )
        advanceUntilIdle()

        seedReadyQuote(viewModel)

        viewModel.swap(viewModel.shownQuote())
        awaitCondition { viewModel.viewState.value.isTransferLoading }

        viewModel.payValue.setTextAndPlaceCursorAtEnd("2")
        Snapshot.sendApplyNotifications()
        awaitCondition { !viewModel.viewState.value.isTransferLoading }
        confirmInputGate.complete(Unit)
        advanceUntilIdle()

        assertNull(viewModel.confirmInput.value)
    }

    @Test
    fun `onPrimaryAction shows price impact warning before swap`() = runTest(testDispatcher) {
        every { assetQuery(walletId.id, solAsset.id) } returns flowOf(solInfo.copy(price = mockPrice(price = 100.0)))
        every { assetQuery(walletId.id, usdcAsset.id) } returns flowOf(usdcInfo.copy(price = mockPrice(price = 1.0)))

        val wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))
        every { getSession() } returns MutableStateFlow(
            mockSession(wallet = wallet),
        )

        var swapCalls = 0
        stubBuildConfirmInput { swapCalls += 1 }

        val viewModel = createViewModel(
            swapSavedState(),
        )
        advanceUntilIdle()

        seedReadyQuote(viewModel)

        viewModel.onPrimaryAction()
        advanceUntilIdle()

        assertNotNull(viewModel.priceImpactConfirmation.value)
        assertEquals(0, swapCalls)
        assertNull(viewModel.confirmInput.value)
        assertEquals(ButtonState.Enabled, viewModel.viewState.value.buttonState.buttonState())
        assertFalse(viewModel.viewState.value.quotesState is GemSwapQuotesState.Failed)
    }

    @Test
    fun `a refreshed quote retires the price impact warning for the old one`() = runTest(testDispatcher) {
        every { assetQuery(walletId.id, solAsset.id) } returns flowOf(solInfo.copy(price = mockPrice(price = 100.0)))
        every { assetQuery(walletId.id, usdcAsset.id) } returns flowOf(usdcInfo.copy(price = mockPrice(price = 1.0)))
        every { getSession() } returns MutableStateFlow(mockSession(wallet = mockWallet(accounts = listOf(mockAccount(chain = solAsset.id.chain)))))
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()
        seedReadyQuote(viewModel)
        viewModel.onPrimaryAction()
        advanceUntilIdle()
        assertNotNull(viewModel.priceImpactConfirmation.value)

        viewModel.setRefreshEnabled(true)
        quoteAnswers.trySend(Result.success(listOf(swapperQuote(toValue = BigInteger("2400000")))))
        awaitCondition { viewModel.viewState.value.quote?.toValue == BigInteger("2400000") }

        assertNull(viewModel.priceImpactConfirmation.value)
    }

    @Test
    fun `taking the offered minimum fills the pay field with it`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        failQuote(viewModel, SwapperException.InputAmountException("500000000"))
        awaitCondition { viewModel.viewState.value.buttonAction.stringRes() == R.string.swap_use_minimum_amount }

        viewModel.onPrimaryAction()
        advanceUntilIdle()

        assertEquals("0.5", viewModel.payValue.text.toString())
    }

    @Test
    fun `small minimum amount uses editable decimal notation`() = runTest(testDispatcher) {
        val viewModel = createViewModel(swapSavedState())
        advanceUntilIdle()

        failQuote(viewModel, SwapperException.InputAmountException("1"))
        awaitCondition { viewModel.viewState.value.buttonAction.stringRes() == R.string.swap_use_minimum_amount }

        viewModel.onPrimaryAction()
        advanceUntilIdle()

        assertEquals("0.000000001", viewModel.payValue.text.toString())
    }

    private fun answerQuote(viewModel: SwapViewModel, quotes: List<SwapperQuote> = listOf(swapperQuote())) {
        viewModel.setRefreshEnabled(true)
        requestQuote(viewModel, "1")
        quoteAnswers.trySend(Result.success(quotes))
        testDispatcher.scheduler.runCurrent()
    }

    private fun swapperQuote(toValue: BigInteger = BigInteger("2500000"), provider: SwapProvider = SwapProvider.UNISWAP_V3) = mockSwapperQuote(
        fromValue = BigInteger("1000000000"),
        toValue = toValue,
        data = mockSwapperProviderData(provider = mockSwapperProviderType(id = provider)),
        request = mockSwapperQuoteRequest(toAsset = mockSwapperQuoteAsset(decimals = 6u)),
    )

    private fun failQuote(viewModel: SwapViewModel, error: Throwable) {
        viewModel.setRefreshEnabled(true)
        requestQuote(viewModel, "1")
        quoteAnswers.trySend(Result.failure(error))
        testDispatcher.scheduler.advanceUntilIdle()
    }

    private fun quoteInput(value: BigInteger, slippageBps: UInt?) = GemSwapQuoteInput(
        request = GemSwapRequest(payAssetId = solAsset.id.toIdentifier(), receiveAssetId = usdcAsset.id.toIdentifier(), value = value, slippageBps = slippageBps),
        useMaxAmount = false,
    )

    private fun requestQuote(viewModel: SwapViewModel, text: String) {
        viewModel.payValue.setTextAndPlaceCursorAtEnd(text)
        Snapshot.sendApplyNotifications()
        testDispatcher.scheduler.advanceUntilIdle()
    }

    private fun stubBuildConfirmInput(beforeReturn: suspend () -> Unit = {}) {
        coEvery { swapQuoteService.transferData(any()) } coAnswers {
            beforeReturn()
            val quote = firstArg<SwapperQuote>()
            mockGemTransferData(
                inputType = TransactionInputType.Swap(
                    fromAsset = solAsset.toGem(),
                    toAsset = usdcAsset.toGem(),
                    swapData = mockSwapData(quote = mockSwapQuote(fromValue = quote.fromValue, toValue = quote.toValue)),
                ),
                recipient = mockGemRecipient(address = solInfo.account.address),
                value = quote.fromValue,
                useMaxAmount = quote.request.options.useMaxAmount,
            )
        }
    }

    private fun awaitCondition(timeoutMs: Long = 2_000, condition: () -> Boolean) {
        val deadline = System.currentTimeMillis() + timeoutMs
        while (!condition() && System.currentTimeMillis() < deadline) {
            testDispatcher.scheduler.advanceUntilIdle()
            Thread.sleep(10)
        }
        assertTrue("condition not met within ${timeoutMs}ms", condition())
    }

    private fun SwapViewModel.shownQuote(): SwapperQuote = requireNotNull(viewState.value.quote)

    private fun seedReadyQuote(viewModel: SwapViewModel) {
        answerQuote(viewModel)
        viewModel.setRefreshEnabled(false)
        awaitCondition { viewModel.viewState.value.buttonState.buttonState() == ButtonState.Enabled && viewModel.viewState.value.quotesState !is GemSwapQuotesState.Failed }
    }
}
