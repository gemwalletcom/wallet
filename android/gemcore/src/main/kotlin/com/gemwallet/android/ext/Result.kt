package com.gemwallet.android.ext

import kotlinx.coroutines.CancellationException
import uniffi.gemstone.GemServiceException

suspend fun <T> runCatchingCancellable(block: suspend () -> T): Result<T> = try {
    Result.success(block())
} catch (error: CancellationException) {
    throw error
} catch (error: Throwable) {
    Result.failure(error)
}

inline fun <T> Result<T>.onVisibleFailure(action: (Throwable) -> Unit): Result<T> = onFailure { error ->
    if (error !is GemServiceException.Cancelled) action(error)
}
