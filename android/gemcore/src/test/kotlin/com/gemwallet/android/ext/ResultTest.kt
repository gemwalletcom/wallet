package com.gemwallet.android.ext

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.gemstone.GemServiceException

class ResultTest {

    @Test
    fun aCancelledPromptIsNotAVisibleFailure() {
        val offline = GemServiceException.Api("offline")
        val shown = mutableListOf<Throwable>()

        Result.failure<Unit>(GemServiceException.Cancelled()).onVisibleFailure { shown += it }
        Result.failure<Unit>(offline).onVisibleFailure { shown += it }
        Result.success(Unit).onVisibleFailure { shown += it }

        assertEquals(listOf<Throwable>(offline), shown)
    }
}
