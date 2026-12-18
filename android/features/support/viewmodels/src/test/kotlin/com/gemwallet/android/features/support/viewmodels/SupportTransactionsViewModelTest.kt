package com.gemwallet.android.features.support.viewmodels

import com.gemwallet.android.application.session.cases.GetCurrentWalletId
import com.gemwallet.android.data.services.store.queries.TransactionsQuery
import com.gemwallet.android.ext.transactions
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockTransactionListItem
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.TransactionId
import com.wallet.core.primitives.TransactionListItem
import com.wallet.core.primitives.WalletId
import io.mockk.every
import io.mockk.mockk
import io.mockk.verify
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemListWindow

@OptIn(ExperimentalCoroutinesApi::class)
class SupportTransactionsViewModelTest {

    private val testDispatcher = StandardTestDispatcher()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(testDispatcher)

    @Test
    fun `a tapped row gives back its transaction`() = runTest(testDispatcher) {
        val item = mockTransactionListItem()
        val viewModel = viewModel(transactionsQuery = query(listOf(item)))
        backgroundScope.launch { viewModel.transactions.collect {} }
        advanceUntilIdle()

        assertEquals(item, viewModel.item(item.transaction.id))
        assertNull(viewModel.item(TransactionId(Chain.Bitcoin, "missing")))
    }

    @Test
    fun `reaching the end of a full page loads the next one`() = runTest(testDispatcher) {
        val firstPage = GemListWindow.transactions.limit
        val transactionsQuery = query(List(firstPage) { mockTransactionListItem() })
        val viewModel = viewModel(transactionsQuery)
        backgroundScope.launch { viewModel.transactions.collect {} }
        advanceUntilIdle()

        viewModel.onEndReached()
        advanceUntilIdle()

        verify { transactionsQuery(WalletId("wallet"), null, firstPage) }
        verify { transactionsQuery(WalletId("wallet"), null, firstPage + firstPage) }
    }

    private fun query(items: List<TransactionListItem>) = mockk<TransactionsQuery> { every { this@mockk(any(), any(), any()) } returns flowOf(items) }

    private fun viewModel(transactionsQuery: TransactionsQuery) = SupportTransactionsViewModel(
        transactionsQuery = transactionsQuery,
        getCurrentWalletId = mockk<GetCurrentWalletId> { every { this@mockk() } returns flowOf(WalletId("wallet")) },
        ioDispatcher = testDispatcher,
    )
}
