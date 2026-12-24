package com.gemwallet.android.features.transactions.viewmodels

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.application.transactions.cases.GetTransactions
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.transactions
import com.gemwallet.android.model.Session
import com.gemwallet.android.testkit.MainDispatcherRule
import com.gemwallet.android.testkit.mockSession
import com.gemwallet.android.testkit.mockWallet
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.TransactionsFilter
import com.wallet.core.primitives.WalletId
import io.mockk.every
import io.mockk.mockk
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOf
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.gemstone.GemListWindow
import uniffi.gemstone.GemTransactionFilter
import uniffi.gemstone.GemTransactionRow
import uniffi.gemstone.GemTransactionsServiceInterface

@OptIn(ExperimentalCoroutinesApi::class)
class TransactionsViewModelFiltersTest {

    private val dispatcher = StandardTestDispatcher()
    private val models = mutableListOf<androidx.lifecycle.ViewModel>()

    @get:Rule
    val mainDispatcherRule = MainDispatcherRule(dispatcher)

    @After
    fun tearDown() {
        models.forEach { it.viewModelScope.cancel() }
        models.clear()
    }

    private val first = mockWallet(id = WalletId("multicoin_0xabc"))
    private val second = mockWallet(id = WalletId("multicoin_0xdef"))

    private val requested = mutableListOf<TransactionsFilter>()
    private val limits = mutableListOf<Int>()

    private fun viewModel(session: MutableStateFlow<Session?>, rows: List<GemTransactionRow> = emptyList()): TransactionsViewModel {
        val service: GemTransactionsServiceInterface = mockk(relaxed = true) {
            every { filterChains(first.toGem()) } returns listOf(Chain.Bitcoin.string, Chain.Ethereum.string)
            every { filterChains(second.toGem()) } returns listOf(Chain.Solana.string)
        }
        val transactions: GetTransactions = mockk {
            every { getTransactions(capture(requested), capture(limits)) } returns flowOf(rows)
            every { stored(any(), any()) } returns emptyList()
        }
        val getSession: GetSession = mockk { every { this@mockk.invoke() } returns session }
        return TransactionsViewModel(getSession, transactions, service, mockk(relaxed = true), dispatcher).also { models.add(it) }
    }

    @Test
    fun `switching wallets drops the previous filters and shows the new wallet chains`() = runTest(dispatcher) {
        val session = MutableStateFlow<Session?>(mockSession(wallet = first))
        val model = viewModel(session)
        model.filter.first { it.chains.isNotEmpty() }

        model.setFilter(model.filter.value.onChains(listOf(Chain.Ethereum.string)).onTypes(listOf(GemTransactionFilter.SWAPS)))
        assertTrue(model.filterView.first { it.isFiltered }.isFiltered)

        session.value = mockSession(wallet = second)

        val cleared = model.filter.first { it.selectedChains.isEmpty() }
        assertTrue(cleared.selectedTypes.isEmpty())
        assertEquals(listOf(Chain.Solana.string), cleared.chains)
    }

    @Test
    fun `a chain selection reaches the activity query`() = runTest(dispatcher) {
        val model = viewModel(MutableStateFlow(mockSession(wallet = first)))
        model.filter.first { it.chains.isNotEmpty() }

        model.setFilter(model.filter.value.onChains(listOf(Chain.Ethereum.string)))
        advanceUntilIdle()

        assertEquals(listOf(Chain.Ethereum), requested.last().chains)
    }

    @Test
    fun `a filter change asks for the first page of the new filter`() = runTest(dispatcher) {
        val page = GemListWindow.transactions.limit
        val model = viewModel(MutableStateFlow(mockSession(wallet = first)), rows = List(page) { mockk(relaxed = true) })
        model.filter.first { it.chains.isNotEmpty() }
        advanceUntilIdle()
        model.onEndReached()
        advanceUntilIdle()
        assertEquals(page * 2, limits.last())
        val before = requested.size

        model.setFilter(model.filter.value.onChains(listOf(Chain.Ethereum.string)))
        advanceUntilIdle()

        assertEquals(listOf(listOf(Chain.Ethereum) to page), requested.drop(before).map { it.chains }.zip(limits.drop(before)))
    }

    @Test
    fun `a details route that is not a transaction id is refused`() {
        assertThrows(IllegalArgumentException::class.java) {
            TransactionViewModel(
                mockk(relaxed = true),
                mockk(relaxed = true),
                mockk(relaxed = true),
                mockk(relaxed = true),
                SavedStateHandle(mapOf(RouteArgument.WalletId.key to "wallet", RouteArgument.TransactionId.key to "not-an-id")),
                dispatcher,
            )
        }
    }
}
