package com.gemwallet.android.ext

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.gemstone.GemErrorText
import uniffi.gemstone.GemServiceException

class ServiceErrorTest {
    @Test
    fun coreServiceErrorsReadAsTheirMessageAndStorageAsUnknown() {
        assertEquals(GemErrorText.Message("Asset not found"), GemServiceException.Api("Asset not found").errorText())
        assertEquals(GemErrorText.Unknown, GemServiceException.Store("disk full").errorText())
    }
}
