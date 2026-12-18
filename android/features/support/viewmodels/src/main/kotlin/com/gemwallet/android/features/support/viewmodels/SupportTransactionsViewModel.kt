package com.gemwallet.android.features.support.viewmodels

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.IoDispatcher
import com.gemwallet.android.application.session.cases.GetCurrentWalletId
import com.gemwallet.android.data.services.store.queries.TransactionsQuery
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.transactions
import com.gemwallet.android.ui.components.list_item.DaySectionedList
import com.gemwallet.android.ui.components.list_item.sectionedByDay
import com.wallet.core.primitives.TransactionId
import com.wallet.core.primitives.TransactionListItem
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import uniffi.gemstone.GemListWindow
import uniffi.gemstone.GemTransactionRow
import uniffi.gemstone.transactionRows
import javax.inject.Inject

@OptIn(ExperimentalCoroutinesApi::class)
@HiltViewModel
class SupportTransactionsViewModel @Inject constructor(transactionsQuery: TransactionsQuery, getCurrentWalletId: GetCurrentWalletId, @param:IoDispatcher private val ioDispatcher: CoroutineDispatcher) : ViewModel() {

    private val window = MutableStateFlow(GemListWindow.transactions)

    private val items: StateFlow<List<TransactionListItem>> = combine(getCurrentWalletId(), window) { walletId, window -> walletId to window.limit }
        .flatMapLatest { (walletId, limit) -> transactionsQuery(walletId, null, limit) }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(), emptyList())

    val transactions: StateFlow<DaySectionedList<GemTransactionRow>> = items
        .map { items -> transactionRows(items.map { it.toGem() }).sectionedByDay(GemTransactionRow::createdAt) }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(), emptyList<GemTransactionRow>().sectionedByDay(GemTransactionRow::createdAt))

    fun item(id: TransactionId): TransactionListItem? = items.value.firstOrNull { it.transaction.id == id }

    fun onEndReached() = window.update { it.onEndReached(items.value.size) }
}
