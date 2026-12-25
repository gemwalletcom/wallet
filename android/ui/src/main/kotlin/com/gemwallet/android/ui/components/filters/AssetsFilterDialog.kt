package com.gemwallet.android.ui.components.filters

import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.input.clearText
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ext.requireChain
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.SearchBar
import com.gemwallet.android.ui.components.dialog.DialogBarClear
import com.gemwallet.android.ui.components.list_item.SwitchProperty
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.wallet.core.primitives.Chain
import uniffi.gemstone.GemAssetsFilterSession

@Composable
fun AssetsFilter(isVisible: Boolean, availableChains: List<Chain>, filter: GemAssetsFilterSession, onConfirm: (GemAssetsFilterSession) -> Unit, onDismissRequest: () -> Unit) {
    val query = rememberTextFieldState()
    LaunchedEffect(isVisible) {
        if (isVisible) {
            query.clearText()
        }
    }

    var chains by rememberSaveable(isVisible, filter) { mutableStateOf(filter.selectedChains) }
    var hasBalance by rememberSaveable(isVisible, filter) { mutableStateOf(filter.hasBalance) }
    val draft = remember(filter, chains, hasBalance) { filter.onChains(chains).onBalance(hasBalance) }
    val view = remember(draft) { draft.viewState() }
    val matchingChains = rememberMatchingChains(availableChains, query.text.toString())
    ModalBottomSheet(
        isVisible = isVisible,
        onDismissRequest = onDismissRequest,
        title = stringResource(R.string.filter_title),
        onConfirm = { onConfirm(draft) },
        actions = {
            if (view.isFiltered) {
                DialogBarClear {
                    query.clearText()
                    chains = emptyList()
                    hasBalance = false
                }
            }
        },
    ) {
        availableChains.takeIf { it.size > 1 }?.let { SearchBar(query) }
        if (view.showsBalanceToggle) {
            HasBalances(isActive = view.hasBalance, onBalanceFilter = { hasBalance = it })
        }
        LazyColumn(modifier = Modifier.fillMaxSize()) {
            selectFilterChain(matchingChains, view.selectedChains.map { it.requireChain() }) { chains = draft.onChainToggled(it.string).selectedChains }
        }
    }
}

@Composable
private fun ColumnScope.HasBalances(isActive: Boolean, onBalanceFilter: (Boolean) -> Unit) {
    SwitchProperty(
        text = stringResource(R.string.filter_has_balance),
        checked = isActive,
        onCheckedChange = onBalanceFilter,
    )
}
