package com.gemwallet.android.features.transfer.viewmodels.confirm

import android.content.Context
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.IoDispatcher
import com.gemwallet.android.application.connection.cases.ObserveRefreshInterval
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.domains.asset.chain
import com.gemwallet.android.domains.confirm.applicationMetadata
import com.gemwallet.android.domains.confirm.asset
import com.gemwallet.android.domains.confirm.pack
import com.gemwallet.android.domains.confirm.unpackTransferData
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.AcquireAssetRequest
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.ConfirmErrorUIModel
import com.gemwallet.android.math.numberFormat
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.infoSheet
import com.gemwallet.android.ui.localization.label
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.models.ButtonState
import com.gemwallet.android.ui.models.ToastMessage
import com.gemwallet.android.ui.models.ToastPresenter
import com.gemwallet.android.ui.models.buttonState
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.gemwallet.android.ui.style.iconRes
import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.FeePriority
import com.wallet.core.primitives.Wallet
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.mapNotNull
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.flow.updateAndGet
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gemstone.GemAcquireAsset
import uniffi.gemstone.GemButtonState
import uniffi.gemstone.GemConfirmAction
import uniffi.gemstone.GemConfirmButton
import uniffi.gemstone.GemConfirmButtonKind
import uniffi.gemstone.GemConfirmErrorInfo
import uniffi.gemstone.GemConfirmFeeSelection
import uniffi.gemstone.GemConfirmHeader
import uniffi.gemstone.GemConfirmSection
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemConfirmRowContent
import uniffi.gemstone.GemConfirmDetails
import uniffi.gemstone.GemConfirmSnapshot
import uniffi.gemstone.GemConfirmTransferServiceInterface
import uniffi.gemstone.GemConfirmation
import uniffi.gemstone.GemInfoAction
import uniffi.gemstone.GemKeystoreAuthentication
import uniffi.gemstone.GemNetworkFeeScreen
import uniffi.gemstone.GemRefreshKind
import uniffi.gemstone.GemSubmitOutcome
import uniffi.gemstone.GemSubmitResult
import uniffi.gemstone.GemTransferData
import uniffi.gemstone.SimulationResult
import uniffi.gemstone.TransactionInputType
import javax.inject.Inject

@OptIn(ExperimentalCoroutinesApi::class)
@HiltViewModel
class ConfirmTransferViewModel @Inject constructor(
    private val getSession: GetSession,
    private val confirmService: GemConfirmTransferServiceInterface,
    private val savedStateHandle: SavedStateHandle,
    observeRefreshInterval: ObserveRefreshInterval,
    private val toastPresenter: ToastPresenter,
    @param:IoDispatcher private val ioDispatcher: CoroutineDispatcher,
    @param:ApplicationContext private val context: Context,
) : ViewModel() {

    private val _snapshot = MutableStateFlow<GemConfirmSnapshot?>(null)
    internal val snapshot: StateFlow<GemConfirmSnapshot?> = _snapshot.asStateFlow()

    private val presentedSheet = MutableStateFlow<GemConfirmErrorInfo?>(null)
    private val _sentTransactionHash = MutableStateFlow<String?>(null)
    val sentTransactionHash: StateFlow<String?> = _sentTransactionHash.asStateFlow()
    val isVerificationVisible = MutableStateFlow(false)
    val isVerificationFailed = MutableStateFlow(false)
    val verificationBridge = PaymentVerificationBridge(::onPaymentVerified, ::onPaymentVerificationFailed)
    private val requestSimulation = MutableStateFlow<SimulationResult?>(null)
    private val requestWallet = MutableStateFlow<Wallet?>(null)

    private val request = savedStateHandle.getStateFlow<String?>(RouteArgument.Params.key, null)
        .filterNotNull()
        .mapNotNull { paramsPack -> unpackTransferData(paramsPack) }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val session = getSession()
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val wallet = combine(requestWallet, session) { requestWallet, session -> requestWallet ?: session?.wallet }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val confirmation = combine(request.filterNotNull(), wallet.filterNotNull()) { request, wallet ->
        confirmService.confirmation(wallet.toGem(), request, requestSimulation.value, numberFormat())
    }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val commands = Channel<GemConfirmation.() -> Unit>(Channel.UNLIMITED)

    init {
        viewModelScope.launch(ioDispatcher) {
            for (action in commands) {
                val confirmation = confirmation.value ?: continue
                confirmation.action()
                confirmation.sync()
            }
        }
        viewModelScope.launch(ioDispatcher) {
            confirmation.filterNotNull().collectLatest { confirmation ->
                confirmation.sync()
                _snapshot.map { it?.revision }.distinctUntilChanged().filterNotNull().collectLatest { revision ->
                    confirmation.preload(revision)
                    confirmation.sync()
                    confirmation.load(revision)
                    confirmation.sync()
                }
            }
        }
    }

    private fun GemConfirmation.sync() {
        val snapshot = _snapshot.updateAndGet { snapshot() } ?: return
        val sheet = snapshot.viewState.sheet ?: return
        presentedSheet.value = sheet
        sheetShown(snapshot.revision)
        _snapshot.update { snapshot() }
    }

    val viewState = _snapshot.map { it?.viewState }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val transfer = combine(request, _snapshot) { request, snapshot -> snapshot?.transfer ?: request }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val sections = viewState.map { it?.sections ?: listOf(GemConfirmSection.Header) }
        .stateIn(viewModelScope, SharingStarted.Eagerly, listOf(GemConfirmSection.Header))

    val payloadChain = transfer.map { it?.inputAsset()?.toPrimitives()?.id?.chain }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val refreshIntervalMillis = payloadChain.filterNotNull()
        .flatMapLatest { observeRefreshInterval.refreshIntervalMillis(GemRefreshKind.Confirm(it.string)) }
        .stateIn(viewModelScope, SharingStarted.Eagerly, 0L)

    val title = viewState.map { it?.title }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val isExternalRequest = transfer.map { it?.inputType?.applicationMetadata != null || it?.inputType is TransactionInputType.Payment }
        .stateIn(viewModelScope, SharingStarted.Eagerly, false)

    val verification = viewState.map { it?.verification }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val button = viewState.map { it?.button ?: loadingButton }
        .stateIn(viewModelScope, SharingStarted.Eagerly, loadingButton)

    val feeRow = viewState.map { it?.feeRow }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val feeScreen: StateFlow<GemNetworkFeeScreen?> = _snapshot.map { it?.networkFee }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private val acquireRequestState = MutableStateFlow<AcquireAssetRequest?>(null)
    val acquireRequest = acquireRequestState.asStateFlow()

    fun loadError(section: GemConfirmSection.Error) = ConfirmErrorUIModel(text = section.error.display().text(context), sheet = section.info)

    val presentedErrorSheet = presentedSheet.map { it?.let(::errorSheet) }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    private fun errorSheet(info: GemConfirmErrorInfo) = info.infoSheet { action ->
        when (action) {
            is GemInfoAction.Acquire -> acquire(action.asset.toPrimitives(), action.acquire)
            is GemInfoAction.LearnMore, is GemInfoAction.Buy, GemInfoAction.Continue -> Unit
        }
    }

    fun acquire(asset: Asset, acquire: GemAcquireAsset) {
        acquireRequestState.value = AcquireAssetRequest(asset = asset, acquire = acquire)
    }

    fun dismissAcquire() = acquireRequestState.update { null }

    fun init(transfer: GemTransferData, simulationResult: SimulationResult? = null, wallet: Wallet? = null) {
        requestSimulation.value = simulationResult
        requestWallet.value = wallet
        viewModelScope.launch(ioDispatcher) {
            val pack = transfer.pack()
            if (savedStateHandle.get<String?>(RouteArgument.Params.key) == pack) {
                return@launch
            }
            savedStateHandle[RouteArgument.Params.key] = pack
        }
    }

    fun showErrorSheet(info: GemConfirmErrorInfo) {
        presentedSheet.value = info
    }

    fun dismissErrorSheet() {
        presentedSheet.value = null
    }

    fun showVerification() {
        isVerificationVisible.value = true
    }

    fun dismissVerification() {
        isVerificationVisible.value = false
    }

    private fun onPaymentVerified() {
        isVerificationVisible.value = false
        command { reload() }
    }

    private fun onPaymentVerificationFailed() {
        isVerificationVisible.value = false
        isVerificationFailed.value = true
    }

    fun dismissVerificationError() {
        isVerificationFailed.value = false
    }

    private val executeError = MutableStateFlow<String?>(null)
    val executeErrorText: StateFlow<String?> = executeError.asStateFlow()

    val buttonLabel: StateFlow<String> = button.map { it.kind.label(context) }
        .stateIn(viewModelScope, SharingStarted.Eagerly, context.getString(R.string.transfer_confirm))

    val buttonState: StateFlow<ButtonState> = button.map { it.state.buttonState() }
        .stateIn(viewModelScope, SharingStarted.Eagerly, ButtonState.Loading)

    val header: StateFlow<GemConfirmHeader?> = _snapshot.map { it?.header }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val payload: StateFlow<GemConfirmSection.Payload?> = sections.map { sections -> sections.firstNotNullOfOrNull { it.payload() } }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val details: StateFlow<GemConfirmDetails?> = sections.map { sections -> sections.firstNotNullOfOrNull { it.details() } }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val isSending: StateFlow<Boolean> = _snapshot.map { it?.phase == GemConfirmPhase.SENDING }
        .stateIn(viewModelScope, SharingStarted.Eagerly, false)

    fun changeFeePriority(priority: FeePriority) = changeFeeSelection(GemConfirmFeeSelection.Priority(priority.toGem()))

    fun changeFeeSelection(selection: GemConfirmFeeSelection) = command { selectFee(selection) }

    fun changePaymentAsset(assetId: AssetId) = command { selectPaymentAsset(assetId.toIdentifier()) }

    fun changeFeeAsset(assetId: AssetId) = command { selectFeeAsset(assetId.toIdentifier()) }

    fun refresh() = command { refresh() }

    private fun command(action: GemConfirmation.() -> Unit) {
        commands.trySend(action)
    }

    fun confirm(requestAuth: (onCancel: () -> Unit, onSuccess: () -> Unit) -> Unit) {
        val confirmation = confirmation.value ?: return
        val snapshot = _snapshot.value ?: return
        when (snapshot.action) {
            GemConfirmAction.EXECUTE -> {
                executeError.value = null
                val started = confirmation.startSend(snapshot.revision)
                confirmation.sync()
                if (!started) return
                requestAuth(
                    {
                        confirmation.cancelSend()
                        confirmation.sync()
                    },
                    { submit(confirmation) },
                )
            }

            GemConfirmAction.LOAD -> command { reload() }

            null -> Unit
        }
    }

    fun dismissExecuteError() {
        executeError.value = null
    }

    private fun submit(confirmation: GemConfirmation) = viewModelScope.launch {
        val outcome = withContext(ioDispatcher + NonCancellable) { confirmation.submit() }
        confirmation.sync()
        when (outcome) {
            is GemSubmitOutcome.Done -> {
                val result = outcome.result
                val message = when (result) {
                    is GemSubmitResult.Signed -> result.message
                    is GemSubmitResult.Sent -> result.message
                }
                message?.let { toastPresenter.emitToast(ToastMessage(it.text(context), it.iconRes())) }
                _sentTransactionHash.value = checkNotNull(result.transactionId())
            }
            is GemSubmitOutcome.Partial -> executeError.value = outcome.error.display().text(context)
            is GemSubmitOutcome.Failed -> executeError.value = outcome.error.display().text(context)
            GemSubmitOutcome.Cancelled, GemSubmitOutcome.Skipped -> Unit
        }
    }

    fun onSentHandled() {
        _sentTransactionHash.value = null
    }
}

private val loadingButton = GemConfirmButton(GemConfirmButtonKind.CONFIRM, GemButtonState.LOADING, GemKeystoreAuthentication.NONE)

private fun GemConfirmSection.payload(): GemConfirmSection.Payload? = when (this) {
    is GemConfirmSection.Payload -> this
    GemConfirmSection.Header,
    is GemConfirmSection.Notice,
    is GemConfirmSection.Details,
    is GemConfirmSection.Message,
    is GemConfirmSection.Warnings,
    is GemConfirmSection.BalanceChanges,
    GemConfirmSection.NetworkFee,
    GemConfirmSection.Verification,
    is GemConfirmSection.Error,
    -> null
}

private fun GemConfirmSection.details(): GemConfirmDetails? = when (this) {
    is GemConfirmSection.Details -> rows.firstNotNullOfOrNull { row ->
        when (row) {
            is GemConfirmRowContent.Details -> row.details
            is GemConfirmRowContent.Row, is GemConfirmRowContent.Recipient, is GemConfirmRowContent.PaymentAsset -> null
        }
    }
    GemConfirmSection.Header,
    is GemConfirmSection.Notice,
    is GemConfirmSection.Message,
    is GemConfirmSection.Warnings,
    is GemConfirmSection.Payload,
    is GemConfirmSection.BalanceChanges,
    GemConfirmSection.NetworkFee,
    GemConfirmSection.Verification,
    is GemConfirmSection.Error,
    -> null
}
