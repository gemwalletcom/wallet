package com.gemwallet.android.features.transactions.presents.list

import com.wallet.core.primitives.TransactionId
import uniffi.gemstone.GemTransactionsFilterSession

internal sealed interface TransactionsAction {
    data object Refresh : TransactionsAction
    data object EndReached : TransactionsAction
    data object ClearFilters : TransactionsAction
    data object Buy : TransactionsAction
    data object Receive : TransactionsAction
    data class OpenTransaction(val transactionId: TransactionId) : TransactionsAction
    data class Filter(val filter: GemTransactionsFilterSession) : TransactionsAction
}
