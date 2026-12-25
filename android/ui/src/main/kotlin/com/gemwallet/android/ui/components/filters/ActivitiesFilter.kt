package com.gemwallet.android.ui.components.filters

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ext.requireChain
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.SearchBar
import com.gemwallet.android.ui.components.dialog.DialogBarClear
import com.gemwallet.android.ui.components.list_item.ListItem
import com.gemwallet.android.ui.components.list_item.ListItemImage
import com.gemwallet.android.ui.components.list_item.ListItemImageStyle
import com.gemwallet.android.ui.components.list_item.ListItemModel
import com.gemwallet.android.ui.components.list_item.ListItemSymbol
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.gemwallet.android.ui.components.screen.SheetExpansion
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.models.ListPosition
import uniffi.gemstone.GemTransactionsFilterSession
import uniffi.gemstone.GemTransactionsFilterView

@Composable
fun TransactionsFilter(isVisible: Boolean, filter: GemTransactionsFilterSession, onConfirm: (GemTransactionsFilterSession) -> Unit, onDismissRequest: () -> Unit) {
    var page by rememberSaveable(isVisible) { mutableStateOf(TransactionsFilterPage.Filter) }
    var chains by rememberSaveable(isVisible, filter) { mutableStateOf(filter.selectedChains) }
    var types by rememberSaveable(isVisible, filter) { mutableStateOf(filter.selectedTypes) }
    val draft = remember(filter, chains, types) { filter.onChains(chains).onTypes(types) }
    val view = remember(draft) { draft.viewState() }
    val showsClear = when (page) {
        TransactionsFilterPage.Filter -> view.isFiltered
        TransactionsFilterPage.Chains -> chains.isNotEmpty()
        TransactionsFilterPage.Types -> types.isNotEmpty()
    }

    ModalBottomSheet(
        isVisible = isVisible,
        onDismissRequest = onDismissRequest,
        expansion = SheetExpansion.Full,
        title = stringResource(
            when (page) {
                TransactionsFilterPage.Filter -> R.string.filter_title
                TransactionsFilterPage.Chains -> R.string.settings_networks_title
                TransactionsFilterPage.Types -> R.string.filter_types
            },
        ),
        onBack = { page = TransactionsFilterPage.Filter }.takeIf { page != TransactionsFilterPage.Filter },
        onConfirm = { onConfirm(draft) }.takeIf { page == TransactionsFilterPage.Filter },
        actions = {
            if (showsClear) {
                DialogBarClear {
                    if (page != TransactionsFilterPage.Types) chains = emptyList()
                    if (page != TransactionsFilterPage.Chains) types = emptyList()
                }
            }
        },
    ) {
        when (page) {
            TransactionsFilterPage.Filter -> FilterRows(view = view, onSelectPage = { page = it })

            TransactionsFilterPage.Chains -> {
                val query = rememberTextFieldState()
                val availableChains = remember(filter.chains) { filter.chains.map { it.requireChain() } }
                val matchingChains = rememberMatchingChains(availableChains, query.text.toString())
                SearchBar(query)
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    selectFilterChain(matchingChains, chains.map { it.requireChain() }) { chains = chains.toggle(it.string) }
                }
            }

            TransactionsFilterPage.Types -> LazyColumn(modifier = Modifier.fillMaxSize()) {
                selectFilterTransactionType(view.types, types) { types = types.toggle(it) }
            }
        }
    }
}

private enum class TransactionsFilterPage {
    Filter,
    Chains,
    Types,
}

@Composable
private fun FilterRows(view: GemTransactionsFilterView, onSelectPage: (TransactionsFilterPage) -> Unit) {
    val context = LocalContext.current
    LazyColumn {
        item {
            ListItem(
                model = ListItemModel(
                    title = stringResource(R.string.settings_networks_title),
                    subtitle = view.chainsSummary.text(context),
                    image = ListItemImage.Drawable(R.drawable.settings_networks),
                ),
                listPosition = ListPosition.First,
                modifier = Modifier.clickable { onSelectPage(TransactionsFilterPage.Chains) }.testTag("filter_networks"),
                accessory = { DataBadgeChevron() },
            )
        }
        item {
            ListItem(
                model = ListItemModel(
                    title = stringResource(R.string.filter_types),
                    subtitle = view.typesSummary.text(context),
                    image = ListItemImage.Symbol(ListItemSymbol.Article, style = ListItemImageStyle.Settings),
                ),
                listPosition = ListPosition.Last,
                modifier = Modifier.clickable { onSelectPage(TransactionsFilterPage.Types) },
                accessory = { DataBadgeChevron() },
            )
        }
    }
}

private fun <T> List<T>.toggle(item: T): List<T> = if (item in this) this - item else this + item
