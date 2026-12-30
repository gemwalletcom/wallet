package com.gemwallet.android.application

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.time.Duration.Companion.minutes

abstract class PromptRequests {

    private val _requests = MutableSharedFlow<CompletableDeferred<Boolean>>(extraBufferCapacity = 1)
    val requests: SharedFlow<CompletableDeferred<Boolean>> = _requests.asSharedFlow()

    suspend fun request(): Boolean {
        val granted = CompletableDeferred<Boolean>()
        if (_requests.subscriptionCount.value == 0 || !_requests.tryEmit(granted)) {
            return false
        }
        return withTimeoutOrNull(timeout) { granted.await() } ?: false
    }

    companion object {
        val timeout = 5.minutes
    }
}
