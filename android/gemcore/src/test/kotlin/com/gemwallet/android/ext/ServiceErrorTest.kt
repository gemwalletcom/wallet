package com.gemwallet.android.ext

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.gemstone.GemErrorText
import uniffi.gemstone.GemServiceException

class ServiceErrorTest {
    @Test
    fun coreServiceErrorsReadAsTheirMessageAndStorageAsUnknown() {
        assertEquals(
            GemErrorText.Message("This referral code isn’t enabled yet. Please try again later."),
            GemServiceException.Api("This referral code isn’t enabled yet. Please try again later.").errorText(),
        )
        assertEquals(GemErrorText.Unknown, GemServiceException.Store("disk full").errorText())
    }
}
