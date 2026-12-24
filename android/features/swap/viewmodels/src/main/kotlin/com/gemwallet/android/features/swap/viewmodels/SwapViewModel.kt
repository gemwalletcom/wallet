package com.gemwallet.android.features.swap.viewmodels

import android.util.Log
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.runtime.snapshotFlow
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.IoDispatcher
import com.gemwallet.android.application.session.cases.GetCurrentWalletId
import com.gemwallet.android.data.services.store.queries.AssetQuery
import com.gemwallet.android.domains.confirm.ConfirmTransferInput
import com.gemwallet.android.domains.gemConfig
import com.gemwallet.android.domains.swap.SwapItemType
import com.gemwallet.android.domains.swap.toGem
import com.gemwallet.android.ext.GemConstants
import com.gemwallet.android.ext.runCatchingCancellable
import com.gemwallet.android.ext.toAssetId
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.math.numberFormat
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.AssetId
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.FlowPreview
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.debounce
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.emptyFlow
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.launchIn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapLatest
import kotlinx.coroutines.flow.merge
import kotlinx.coroutines.flow.onEach
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gemstone.GemButtonState
import uniffi.gemstone.GemInfoTopic
import uniffi.gemstone.GemPercentageStyle
import uniffi.gemstone.GemSlippageSelection
import uniffi.gemstone.GemSlippageSession
import uniffi.gemstone.GemSlippageViewState
import uniffi.gemstone.GemSwapButtonAction
import uniffi.gemstone.GemSwapErrorDisplay
import uniffi.gemstone.GemSwapPairSelection
import uniffi.gemstone.GemSwapQuoteInput
import uniffi.gemstone.GemSwapQuoteServiceInterface
import uniffi.gemstone.GemSwapRequest
import uniffi.gemstone.GemSwapTransferPhase
import uniffi.gemstone.GemSwapViewState
import uniffi.gemstone.SwapProvider
import uniffi.gemstone.SwapperException
import uniffi.gemstone.SwapperQuote
import uniffi.gemstone.amountForPercent
import uniffi.gemstone.formattedPercentage
import uniffi.gemstone.newSlippageSession
import uniffi.gemstone.swapErrorDisplay
import java.math.BigInteger
import javax.inject.Inject
import kotlin.time.Duration

@OptIn(ExperimentalCoroutinesApi::class, FlowPreview::class)
@HiltViewModel
class SwapViewModel @Inject constructor(
    private val getCurrentWalletId: GetCurrentWalletId,
    private val assetQuery: AssetQuery,
    private val savedStateHandle: SavedStateHandle,
    private val service: GemSwapQuoteServiceInterface,
    @param:IoDispatcher private val ioDispatcher: CoroutineDispatcher,
) : ViewModel() {

    val infoSheet = MutableStateFlow<GemInfoTopic?>(null)
    private val _quoteDataError = MutableStateFlow<GemSwapErrorDisplay?>(null)
    val quoteDataError: StateFlow<GemSwapErrorDisplay?> = _quoteDataError.asStateFlow()
    private val _priceImpactConfirmation = MutableStateFlow<SwapPriceImpactConfirmation?>(null)
    val priceImpactConfirmation: StateFlow<SwapPriceImpactConfirmation?> = _priceImpactConfirmation.asStateFlow()
    private val _confirmInput = MutableStateFlow<ConfirmTransferInput?>(null)
    val confirmInput: StateFlow<ConfirmTransferInput?> = _confirmInput.asStateFlow()
    private var confirmTransfer: GemSwapTransferPhase? = null

    private val session = MutableStateFlow(service.newSession())
    private val draftProvider = MutableStateFlow<SwapProvider?>(null)

    val payValue: TextFieldState = TextFieldState()

    private val payValueFlow = snapshotFlow { payValue.text }
        .map { it.toString() }
        .stateIn(viewModelScope, SharingStarted.Eagerly, "")

    private val settledPayValue = payValueFlow
        .debounce(GemConstants.swapQuoteDebounce)
        .stateIn(viewModelScope, SharingStarted.Eagerly, "")

    private var presetPayValue: String? = null

    private val selectedSlippageBps = MutableStateFlow<UInt?>(null)
    val selectedSlippage: StateFlow<UInt?> = selectedSlippageBps.asStateFlow()

    private val slippageSession = MutableStateFlow<GemSlippageSession?>(null)
    val slippage: StateFlow<GemSlippageViewState?> = slippageSession
        .map { it?.viewState() }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val refreshRequests = MutableSharedFlow<Unit>(extraBufferCapacity = 1)
    private val refreshEnabled = MutableStateFlow(false)
    private val quoteRefreshEnabled = combine(refreshEnabled, session) { isEnabled, quoteSession -> quoteSession.refreshesQuotes(isEnabled) }
        .distinctUntilChanged()

    private val payAssetIdFlow = savedStateHandle.getStateFlow<String?>(RouteArgument.FromAssetId.key, null)
        .map { it?.toAssetId() }

    private val receiveAssetIdFlow = savedStateHandle.getStateFlow<String?>(RouteArgument.ToAssetId.key, null)
        .map { it?.toAssetId() }

    val payAsset = payAssetIdFlow
        .flatMapLatest { assetId -> assetId?.let { assetInfo(it) } ?: flow { emit(null) } }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val receiveAsset = receiveAssetIdFlow
        .flatMapLatest { assetId -> assetId?.let { assetInfo(it) } ?: flow { emit(null) } }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val quoteInput: StateFlow<GemSwapQuoteInput?> = session.map { it.input }
        .distinctUntilChanged()
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val quoteRequests = quoteInput
        .distinctUntilChangedBy { it?.request }
        .flatMapLatest { input ->
            if (input == null) {
                return@flatMapLatest emptyFlow<Unit>()
            }

            quoteRefreshEnabled.flatMapLatest { isEnabled ->
                if (!isEnabled) {
                    return@flatMapLatest emptyFlow()
                }

                val isSettled = payValueFlow.value == settledPayValue.value || payValueFlow.value == presetPayValue
                val debounce = if (isSettled) Duration.ZERO else GemConstants.swapQuoteDebounce
                merge(flowOf(debounce), refreshRequests.map { Duration.ZERO })
                    .mapLatest { wait ->
                        delay(wait)
                        while (currentCoroutineContext().isActive) {
                            onQuoteFetchStarted(input.request)
                            if (!requestQuotes(input)) {
                                break
                            }
                            delay(GemConstants.swapQuoteRefreshInterval)
                        }
                    }
            }
        }
        .flowOn(ioDispatcher)

    private val currency = service.getCurrency()

    val viewState: StateFlow<GemSwapViewState> = combine(session, payAsset, receiveAsset) { quoteSession, pay, receive ->
        quoteSession.viewState(pay?.toGem(), receive?.toGem(), currency)
    }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.Eagerly, session.value.viewState(null, null, currency))

    val detailsState: StateFlow<GemSwapViewState> = combine(session, draftProvider, payAsset, receiveAsset) { quoteSession, provider, pay, receive ->
        (provider?.let(quoteSession::onProviderSelected) ?: quoteSession).viewState(pay?.toGem(), receive?.toGem(), currency)
    }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.Eagerly, viewState.value)

    init {
        viewModelScope.launch {
            selectedSlippageBps.value = service.slippageBps()
        }
        combine(payValueFlow, payAsset, receiveAsset, selectedSlippageBps) { text, pay, receive, slippageBps ->
            session.update { it.onInputChanged(text, pay?.asset?.toGem(), receive?.asset?.toGem(), pay?.balance?.available ?: BigInteger.ZERO, slippageBps, numberFormat()) }
        }
            .flowOn(ioDispatcher)
            .launchIn(viewModelScope)
        quoteRequests
            .launchIn(viewModelScope)
        viewState.map { it.firstQuoteWait }
            .distinctUntilChanged()
            .mapLatest { wait ->
                wait ?: return@mapLatest
                delay(wait.milliseconds.toLong())
                session.update { it.onFirstQuoteWaitEnded(wait.request) }
            }
            .launchIn(viewModelScope)
        combine(payAssetIdFlow, receiveAssetIdFlow) { pay, receive -> listOfNotNull(pay, receive).map { it.toIdentifier() } }
            .distinctUntilChanged()
            .mapLatest(::refreshPair)
            .launchIn(viewModelScope)
        // A refreshed quote retires the warning for the old one; Continue on it would start nothing.
        viewState.map { it.quote }
            .distinctUntilChanged()
            .onEach { quote -> _priceImpactConfirmation.update { it?.takeIf { pending -> pending.quote == quote } } }
            .launchIn(viewModelScope)
        viewModelScope.launch { suggestPair() }
    }

    private suspend fun suggestPair() {
        val payAssetId = savedStateHandle.get<String?>(RouteArgument.FromAssetId.key)
        val receiveAssetId = savedStateHandle.get<String?>(RouteArgument.ToAssetId.key)
        if (payAssetId != null && receiveAssetId != null) {
            return
        }
        val suggestion = service.suggestPair(payAssetId, receiveAssetId) ?: return
        savedStateHandle[RouteArgument.FromAssetId.key] = suggestion.payAssetId
        savedStateHandle[RouteArgument.ToAssetId.key] = suggestion.receiveAssetId
    }

    fun onSelect(type: SwapItemType, assetId: AssetId) {
        val selection = GemSwapPairSelection(
            payAssetId = payAsset.value?.asset?.id?.toIdentifier(),
            receiveAssetId = receiveAsset.value?.asset?.id?.toIdentifier(),
        ).selectAsset(type.toGem(), assetId.toIdentifier())
        val payChanged = selection.payAssetId != payAsset.value?.asset?.id?.toIdentifier()
        savedStateHandle[RouteArgument.FromAssetId.key] = selection.payAssetId
        savedStateHandle[RouteArgument.ToAssetId.key] = selection.receiveAssetId
        if (payChanged) {
            payValue.clearText()
        }
    }

    fun switchSwap() = viewModelScope.launch {
        val payAssetId = payAsset.value?.asset?.id?.toIdentifier()
        val receiveAssetId = receiveAsset.value?.asset?.id?.toIdentifier()
        savedStateHandle[RouteArgument.FromAssetId.key] = receiveAssetId
        savedStateHandle[RouteArgument.ToAssetId.key] = payAssetId
        payValue.clearText()
    }

    fun selectProvider(provider: SwapProvider) {
        draftProvider.value = provider
    }

    fun confirmDetails() {
        draftProvider.value?.let { provider -> session.update { it.onProviderSelected(provider) } }
        closeDetails()
    }

    fun closeDetails() {
        draftProvider.value = null
    }

    fun openSlippage() {
        val chain = payAsset.value?.asset?.id?.chain ?: return
        val selection = selectedSlippageBps.value?.let { GemSlippageSelection.Manual(it) } ?: GemSlippageSelection.Auto
        slippageSession.value = newSlippageSession(selection, chain.string, numberFormat())
    }

    fun onSlippageAuto(isAuto: Boolean) {
        slippageSession.update { it?.onAuto(isAuto) }
    }

    fun onSlippageInput(text: String) {
        slippageSession.update { it?.onInput(text) }
    }

    fun confirmSlippage() {
        val state = slippageSession.value?.viewState()?.takeIf { it.allowsConfirm } ?: return
        closeSlippage()
        setSlippage((state.selection as? GemSlippageSelection.Manual)?.bps)
    }

    fun closeSlippage() {
        slippageSession.value = null
    }

    private fun setSlippage(slippageBps: UInt?) {
        if (slippageBps == selectedSlippageBps.value) {
            return
        }
        selectedSlippageBps.update { slippageBps }
        viewModelScope.launch(ioDispatcher) {
            runCatchingCancellable { service.setSlippageBps(slippageBps) }
                .onFailure { Log.e(TAG, "saving the slippage failed", it) }
        }
    }

    fun onSelectPercent(percent: Int) {
        val asset = payAsset.value ?: return
        val value = amountForPercent(asset.balance.available, percent.toUInt())
        val text = numberFormat().inputText(value.toString(), asset.asset.decimals) ?: return
        setPresetPayValue(text)
    }

    fun refresh() {
        val input = quoteInput.value ?: return
        session.update { it.onRefreshRequested(input.request) }
        refreshRequests.tryEmit(Unit)
    }

    fun onPrimaryAction() {
        val state = viewState.value
        if (state.buttonState != GemButtonState.ENABLED) {
            return
        }
        when (val action = state.buttonAction) {
            GemSwapButtonAction.Swap -> {
                val quote = state.quote ?: return
                val priceImpact = state.details?.summary?.priceImpactRow
                if (priceImpact?.warning != null) {
                    service.unavailableTopic()?.let { topic ->
                        infoSheet.value = topic
                        return
                    }
                    _priceImpactConfirmation.value = SwapPriceImpactConfirmation(quote, priceImpact)
                } else {
                    swap(quote)
                }
            }

            GemSwapButtonAction.RetryQuote -> refresh()

            is GemSwapButtonAction.UseMinimumAmount -> setMinimumAmount()

            GemSwapButtonAction.InsufficientBalance -> Unit
        }
    }

    fun dismissPriceImpactConfirmation() {
        _priceImpactConfirmation.value = null
    }

    fun setRefreshEnabled(isEnabled: Boolean) {
        if (isEnabled && !refreshEnabled.value) {
            session.update { it.onRefreshResumed() }
        }
        refreshEnabled.value = isEnabled
    }

    fun swap(quote: SwapperQuote) = viewModelScope.launch(ioDispatcher) {
        service.unavailableTopic()?.let { topic ->
            infoSheet.value = topic
            return@launch
        }
        val started = session.value.startTransfer(quote) ?: return@launch
        val transfer = started.transferPhase
        session.value = started

        val params = try {
            service.transferData(quote)
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            if (session.value.transferPhase != transfer) {
                return@launch
            }
            val swapError = error as? SwapperException ?: SwapperException.TransactionException(error.message ?: error.toString())
            session.update { it.onTransferFailed(transfer, swapError) }
            _quoteDataError.value = swapErrorDisplay(swapError, payAsset.value?.asset?.toGem())
            return@launch
        }
        if (session.value.transferPhase != transfer) {
            return@launch
        }
        confirmTransfer = transfer
        _confirmInput.value = ConfirmTransferInput(params)
    }

    fun dismissQuoteError() {
        _quoteDataError.value = null
    }

    fun onConfirmOpened() {
        _confirmInput.value = null
        val transfer = confirmTransfer ?: return
        confirmTransfer = null
        session.update { it.onTransferHandedOff(transfer) }
    }

    private suspend fun refreshPair(assetIds: List<String>) = withContext(ioDispatcher) {
        runCatchingCancellable { service.refreshPair(assetIds) }
            .getOrNull()
            ?.forEach { Log.e(TAG, "pair refresh failed at ${it.step}: ${it.message}") }
    }

    private fun assetInfo(assetId: AssetId) = getCurrentWalletId().flatMapLatest { walletId -> assetQuery(walletId.id, assetId) }

    private fun onQuoteFetchStarted(requestKey: GemSwapRequest) {
        session.update { it.onQuoteStart(requestKey) }
    }

    private suspend fun requestQuotes(input: GemSwapQuoteInput): Boolean {
        val quoteProviders = try {
            service.quoteProviders(input)
        } catch (error: Throwable) {
            if (error is CancellationException) throw error
            val quoteError = error as? SwapperException ?: SwapperException.ComputeQuoteException(error.message ?: error.toString())
            session.update { it.onQuotesFailed(input.request, quoteError) }
            return false
        }
        session.update { it.onQuotesRequested(input.request, quoteProviders.providers) }
        coroutineScope {
            quoteProviders.providers.forEach { provider ->
                launch {
                    val answer = service.quote(quoteProviders.request, provider)
                    session.update { it.onProviderAnswer(input.request, answer) }
                }
            }
        }
        return session.value.refreshesQuotes(true)
    }

    private fun setMinimumAmount() {
        val asset = payAsset.value?.asset ?: return
        val text = session.value.minimumAmountText(asset.toGem(), numberFormat()) ?: return
        setPresetPayValue(text)
    }

    private fun setPresetPayValue(text: String) {
        presetPayValue = text
        payValue.clearText()
        payValue.setTextAndPlaceCursorAtEnd(text)
    }

    companion object {
        val percentSuggestions = gemConfig.getSwapConfig().amountPercentPresets.map { formattedPercentage(it.toDouble(), GemPercentageStyle.UNSIGNED_COMPACT) }
    }
}

private const val TAG = "Swap"
