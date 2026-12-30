package com.gemwallet.android.application

import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class PromptRequestsTest {

    private val requests = object : PromptRequests() {}

    @Test
    fun `a request without a screen is refused`() = runTest {
        assertFalse(requests.request())
    }

    @Test
    fun `a request returns the answer of the screen`() = runTest {
        for (answer in listOf(true, false)) {
            val screen = launch(UnconfinedTestDispatcher(testScheduler)) { requests.requests.collect { it.complete(answer) } }

            assertEquals(answer, requests.request())
            screen.cancel()
        }
    }

    @Test
    fun `a request the screen never answers is refused`() = runTest {
        val screen = launch(UnconfinedTestDispatcher(testScheduler)) { requests.requests.collect {} }

        assertFalse(requests.request())
        screen.cancel()
    }
}
