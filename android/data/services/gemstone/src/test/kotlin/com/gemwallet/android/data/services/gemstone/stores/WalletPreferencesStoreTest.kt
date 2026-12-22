package com.gemwallet.android.data.services.gemstone.stores

import android.content.Context
import android.content.SharedPreferences
import io.mockk.every
import io.mockk.mockk
import io.mockk.verifyOrder
import org.junit.Assert.assertThrows
import org.junit.Test
import uniffi.gemstone.GemServiceException

class WalletPreferencesStoreTest {

    private val editor = mockk<SharedPreferences.Editor> { every { putString(any(), any()) } returns this@mockk }
    private val context = mockk<Context> {
        every { getSharedPreferences(any(), any()) } returns mockk {
            every { edit() } returns editor
            every { getString("key", null) } returns "previous"
        }
    }

    @Test
    fun `a write that does not reach the disk fails and is not read back`() {
        val store = GemstoneWalletPreferencesStore(context)

        every { editor.commit() } returns true
        store.set("wallet", "key", "value")

        every { editor.commit() } returns false
        assertThrows(GemServiceException.Platform::class.java) { store.set("wallet", "key", "next") }
        verifyOrder {
            editor.putString("key", "next")
            editor.commit()
            editor.putString("key", "previous")
            editor.commit()
        }
    }
}
