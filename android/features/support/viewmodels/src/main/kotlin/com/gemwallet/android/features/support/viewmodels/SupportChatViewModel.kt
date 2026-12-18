package com.gemwallet.android.features.support.viewmodels

import android.content.Context
import android.net.Uri
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.IoDispatcher
import com.gemwallet.android.application.device.cases.EnablePushForSupport
import com.gemwallet.android.application.support.cases.ClearSupportTyping
import com.gemwallet.android.application.support.cases.GetSupportTyping
import com.gemwallet.android.application.support.cases.SendSupportMessage
import com.gemwallet.android.data.services.store.queries.SupportMessagesQuery
import com.gemwallet.android.ext.errorText
import com.gemwallet.android.ext.runCatchingCancellable
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.serializer.packRoutePayload
import com.gemwallet.android.serializer.unpackRoutePayload
import com.gemwallet.android.ui.localization.text
import com.wallet.core.primitives.SupportAttachment
import com.wallet.core.primitives.SupportMessage
import com.wallet.core.primitives.TransactionListItem
import dagger.hilt.android.lifecycle.HiltViewModel
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import uniffi.gemstone.GemEmptyStateKind
import uniffi.gemstone.GemErrorText
import uniffi.gemstone.GemListPhase
import uniffi.gemstone.GemLoadState
import uniffi.gemstone.GemPushResult
import uniffi.gemstone.GemSupportAttachmentRow
import uniffi.gemstone.GemSupportServiceInterface
import uniffi.gemstone.emptyState
import uniffi.gemstone.listPhase
import uniffi.gemstone.supportAttachment
import javax.inject.Inject

@HiltViewModel
class SupportChatViewModel @Inject constructor(
    private val supportService: GemSupportServiceInterface,
    private val sendSupportMessage: SendSupportMessage,
    private val supportMessagesQuery: SupportMessagesQuery,
    private val getSupportTyping: GetSupportTyping,
    private val clearSupportTyping: ClearSupportTyping,
    private val enablePushForSupport: EnablePushForSupport,
    private val imageAttachmentFactory: SupportImageAttachmentFactory,
    @param:IoDispatcher private val ioDispatcher: CoroutineDispatcher,
    @param:ApplicationContext private val context: Context,
    private val savedStateHandle: SavedStateHandle,
) : ViewModel() {

    private val messages = supportMessagesQuery()
        .stateIn(viewModelScope, SharingStarted.Eagerly, emptyList())

    val days = messages
        .map(::buildSupportChatDays)
        .stateIn(viewModelScope, SharingStarted.Eagerly, emptyList())

    val typingAgentName = getSupportTyping.typingAgent()
        .map { it?.name }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val shownAttachment: StateFlow<GemSupportAttachmentRow?> = savedStateHandle.getStateFlow<String?>(ATTACHMENT_KEY, null)
        .map { payload -> payload?.let { unpackRoutePayload<SupportAttachment>(it) }?.let { supportAttachment(it.toGem()) } }
        .stateIn(viewModelScope, SharingStarted.Eagerly, null)

    val messageState = TextFieldState()

    private val errorState = MutableStateFlow<String?>(null)
    val error: StateFlow<String?> = errorState.asStateFlow()

    private val loadState = MutableStateFlow<GemLoadState>(GemLoadState.Loading)

    val phase: StateFlow<GemListPhase> = combine(messages, loadState) { messages, state -> listPhase(state, messages.isNotEmpty(), emptyState(GemEmptyStateKind.SUPPORT)) }
        .stateIn(viewModelScope, SharingStarted.Eagerly, listPhase(loadState.value, false, emptyState(GemEmptyStateKind.SUPPORT)))

    init {
        viewModelScope.launch(ioDispatcher) {
            val state = enablePushForSupport.enablePushForSupport() ?: return@launch
            (state.result as? GemPushResult.NotRegistered)?.let { errorState.value = it.error.text(context) }
        }
    }

    fun load() = viewModelScope.launch(ioDispatcher) {
        val shown = messages.first()
        loadState.update { supportService.refresh(shown.map { it.toGem() }) }
    }

    fun sendMessage() {
        val text = messageState.text.trim().toString()
        if (text.isEmpty()) return
        messageState.clearText()
        val attached = attachment()
        removeAttachment()
        viewModelScope.launch(ioDispatcher) {
            alertOnFailure { sendSupportMessage.sendText(text, attached) }
        }
    }

    fun sendImages(uris: List<Uri>) = viewModelScope.launch(ioDispatcher) {
        alertOnFailure {
            val images = uris.map { imageAttachmentFactory.fromUri(it) }
            if (images.contains(null)) {
                errorState.value = GemErrorText.NotSupported.text(context)
            }
            sendSupportMessage.sendImages(images.filterNotNull())
        }
    }

    fun retry(message: SupportMessage) = viewModelScope.launch(ioDispatcher) {
        alertOnFailure { sendSupportMessage.retry(message) }
    }

    override fun onCleared() {
        clearSupportTyping.clearTyping()
    }

    private suspend fun alertOnFailure(block: suspend () -> Unit) {
        runCatchingCancellable(block).onFailure { errorState.value = it.errorText().text(context) }
    }

    fun attachTransaction(item: TransactionListItem) {
        savedStateHandle[ATTACHMENT_KEY] = (SupportAttachment.Transaction(item) as SupportAttachment).packRoutePayload()
    }

    fun removeAttachment() {
        savedStateHandle[ATTACHMENT_KEY] = null
    }

    private fun attachment(): SupportAttachment? = savedStateHandle.get<String>(ATTACHMENT_KEY)?.let { unpackRoutePayload<SupportAttachment>(it) }

    fun clearError() = errorState.update { null }

    companion object {
        private const val TAG = "SupportChat"
        private const val ATTACHMENT_KEY = "attachment"
    }
}
