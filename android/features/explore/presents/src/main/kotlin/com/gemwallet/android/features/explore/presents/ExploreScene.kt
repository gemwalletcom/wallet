package com.gemwallet.android.features.explore.presents

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.domains.search.WalletSearchTag
import com.gemwallet.android.domains.search.toWalletSearchTag
import com.gemwallet.android.ext.errorText
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.features.explore.presents.components.ExploreAssetCards
import com.gemwallet.android.features.explore.presents.components.ExploreMarkets
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.empty.EmptyAction
import com.gemwallet.android.ui.components.empty.EmptyStateView
import com.gemwallet.android.ui.components.list_item.AssetListItem
import com.gemwallet.android.ui.components.list_item.GemListRowView
import com.gemwallet.android.ui.components.list_item.SearchListItem
import com.gemwallet.android.ui.components.list_item.SubheaderItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.screen.PullToRefreshBox
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.theme.paddingLarge
import uniffi.gemstone.AssetList
import uniffi.gemstone.GemExplore
import uniffi.gemstone.GemExploreAssetItem
import uniffi.gemstone.GemExploreLayout
import uniffi.gemstone.GemExploreList
import uniffi.gemstone.GemExploreSection
import uniffi.gemstone.GemListRow
import uniffi.gemstone.GemLoadState
import uniffi.gemstone.GemSearchListRow
import uniffi.gemstone.GemServiceException
import uniffi.gemstone.MarketMetric

@Composable
internal fun ExploreScene(explore: GemExplore, isRefreshing: Boolean, listState: LazyListState, onAction: (ExploreAction) -> Unit) {
    val onRefresh: () -> Unit = { onAction(ExploreAction.Refresh) }
    val onOpenChart: (MarketMetric) -> Unit = { onAction(ExploreAction.OpenChart(it)) }
    val onOpenList: (WalletSearchTag, String) -> Unit = { scope, title -> onAction(ExploreAction.OpenList(scope, title)) }
    val onOpenLists: (List<AssetList>) -> Unit = { lists -> onAction(ExploreAction.OpenLists(lists.map { it.toPrimitives() })) }
    val onOpenAsset: (GemExploreAssetItem) -> Unit = { onAction(ExploreAction.OpenAsset(it.asset.toPrimitives().id)) }

    Scene(title = stringResource(R.string.explore_title)) {
        PullToRefreshBox(
            modifier = Modifier.fillMaxSize(),
            isRefreshing = isRefreshing,
            onRefresh = onRefresh,
        ) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                state = listState,
            ) {
                when (val state = explore.state) {
                    GemLoadState.Loading -> item { GemListRowView(row = GemListRow.Loading, listPosition = ListPosition.Single) }
                    is GemLoadState.Error -> item { ExploreError(error = state.error, onTryAgain = onRefresh) }
                    GemLoadState.Data, GemLoadState.NoData -> exploreSections(explore.sections, onOpenChart, onOpenList, onOpenLists, onOpenAsset)
                }
            }
        }
    }
}

private fun LazyListScope.exploreSections(
    sections: List<GemExploreSection>,
    onOpenChart: (MarketMetric) -> Unit,
    onOpenList: (WalletSearchTag, String) -> Unit,
    onOpenLists: (List<AssetList>) -> Unit,
    onOpenAsset: (GemExploreAssetItem) -> Unit,
) {
    sections.forEach { section ->
        when (section) {
            is GemExploreSection.Markets -> item { ExploreMarkets(stats = section.stats, onClick = onOpenChart) }

            is GemExploreSection.Assets -> {
                item { ExploreListHeader(list = section.list, scope = section.scope.toWalletSearchTag(), onOpenList = onOpenList) }
                when (section.layout) {
                    GemExploreLayout.CARDS -> item { ExploreAssetCards(items = section.items, onClick = onOpenAsset) }

                    GemExploreLayout.ROWS -> itemsPositioned(section.items) { position, item ->
                        AssetListItem(
                            row = item.row,
                            listPosition = position,
                            modifier = Modifier.clickable { onOpenAsset(item) },
                            accessory = { DataBadgeChevron() },
                        )
                    }
                }
            }

            is GemExploreSection.Lists -> {
                item { SubheaderItem(R.string.common_lists, if (section.hasMore) ({ onOpenLists(section.lists) }) else null) }
                searchListItems(rows = section.rows, onOpenList = onOpenList)
            }
        }
    }
}

internal fun LazyListScope.searchListItems(rows: List<GemSearchListRow>, onOpenList: (WalletSearchTag, String) -> Unit) {
    itemsPositioned(rows) { position, row ->
        SearchListItem(row = row, listPosition = position, onClick = { onOpenList(WalletSearchTag.List(row.list.id), row.list.name) })
    }
}

@Composable
private fun ExploreListHeader(list: GemExploreList, scope: WalletSearchTag, onOpenList: (WalletSearchTag, String) -> Unit) {
    val title = list.text(LocalContext.current)
    SubheaderItem(title = title, onClick = { onOpenList(scope, title) })
}

@Composable
private fun ExploreError(error: GemServiceException, onTryAgain: () -> Unit) {
    val context = LocalContext.current
    EmptyStateView(
        title = stringResource(R.string.errors_error_occurred),
        description = error.errorText().text(context),
        buttons = listOf(EmptyAction(title = stringResource(R.string.common_try_again), onClick = onTryAgain)),
        modifier = Modifier.padding(vertical = paddingLarge),
    )
}
