package com.wallet

import com.gemwallet.android.math.parseInputNumber
import com.gemwallet.android.math.parseInputNumberOrNull
import com.gemwallet.android.math.plainInputNumber
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import java.math.BigDecimal
import java.util.Locale

class TestNumberParse {

    private val defaultLocale = Locale.getDefault()

    @Before
    fun pinCommaLocale() {
        Locale.setDefault(Locale.GERMANY)
    }

    @After
    fun restoreLocale() {
        Locale.setDefault(defaultLocale)
    }

    @Test
    fun testTypedNumberParsesInTheDeviceLocale() {
        assertEquals(BigDecimal("0.1"), "0,1".parseInputNumber())
        assertEquals(BigDecimal("1"), "1".parseInputNumber())
        assertEquals(BigDecimal("1.13"), "1,13".parseInputNumber())
        assertEquals(BigDecimal("730.1234567"), "730,1234567".parseInputNumber())
    }

    @Test
    fun testPlainNumberLeavesNothingWhenNoNumberWasTyped() {
        assertEquals("", "".plainInputNumber())
        assertEquals("", "abc".plainInputNumber())
        assertNull("abc".parseInputNumberOrNull())
    }
}
