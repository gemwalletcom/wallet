package com.gemwallet.android.features.support.presents

import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.res.stringResource
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.features.support.viewmodels.SupportTransactionsViewModel
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.LoadOnListEnd
import com.gemwallet.android.ui.components.filters.FormDialog
import com.gemwallet.android.ui.components.list_item.rememberDateSections
import com.gemwallet.android.ui.components.list_item.transaction.transactionsList
import com.gemwallet.android.ui.components.screen.SheetExpansion
import com.wallet.core.primitives.TransactionListItem

@Composable
internal fun SupportTransactionsDialog(isVisible: Boolean, onSelect: (TransactionListItem) -> Unit, onDismiss: () -> Unit, viewModel: SupportTransactionsViewModel = hiltViewModel()) {
    FormDialog(
        isVisible = isVisible,
        title = stringResource(R.string.activity_title),
        expansion = SheetExpansion.Full,
        onDismiss = onDismiss,
    ) {
        val transactions by viewModel.transactions.collectAsStateWithLifecycle()
        val sections = rememberDateSections(transactions)
        val listState = rememberLazyListState()
        LoadOnListEnd(listState, viewModel::onEndReached)
        LazyColumn(state = listState) {
            transactionsList(
                sections = sections,
                onTransactionClick = { id ->
                    viewModel.item(id)?.let(onSelect)
                    onDismiss()
                },
            )
        }
    }
}
