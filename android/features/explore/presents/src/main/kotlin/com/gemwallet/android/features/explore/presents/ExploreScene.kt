package com.gemwallet.android.features.explore.presents

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import com.gemwallet.android.domains.search.toWalletSearchTag
import com.gemwallet.android.ext.errorText
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.features.explore.presents.components.ExploreAssetCards
import com.gemwallet.android.features.explore.presents.components.ExploreMarkets
import com.gemwallet.android.features.explore.presents.components.ExploreSearchField
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.empty.EmptyAction
import com.gemwallet.android.ui.components.empty.EmptyStateView
import com.gemwallet.android.ui.components.list_item.AssetListItem
import com.gemwallet.android.ui.components.list_item.GemListRowView
import com.gemwallet.android.ui.components.list_item.SubheaderItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.screen.PullToRefreshBox
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.localization.titleRes
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.theme.WalletTheme
import com.gemwallet.android.ui.theme.paddingLarge
import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import uniffi.gemstone.GemAssetIcon
import uniffi.gemstone.GemAssetIconImage
import uniffi.gemstone.GemAssetItemRow
import uniffi.gemstone.GemAssetItemTrailing
import uniffi.gemstone.GemExplore
import uniffi.gemstone.GemExploreAssetItem
import uniffi.gemstone.GemExploreLayout
import uniffi.gemstone.GemExploreList
import uniffi.gemstone.GemExploreSection
import uniffi.gemstone.GemExploreStat
import uniffi.gemstone.GemFormattedNumber
import uniffi.gemstone.GemListRow
import uniffi.gemstone.GemLoadState
import uniffi.gemstone.GemLocalizedText
import uniffi.gemstone.GemNumberDisplay
import uniffi.gemstone.GemNumberNotation
import uniffi.gemstone.GemNumberRounding
import uniffi.gemstone.GemNumberUnit
import uniffi.gemstone.GemPrecision
import uniffi.gemstone.GemRowText
import uniffi.gemstone.GemSearchScope
import uniffi.gemstone.GemServiceException
import uniffi.gemstone.GemValueTone
import kotlin.math.abs

@Composable
internal fun ExploreScene(explore: GemExplore, isRefreshing: Boolean, listState: LazyListState, onAction: (ExploreAction) -> Unit) {
    val onSearch: () -> Unit = { onAction(ExploreAction.Search) }
    val onRefresh: () -> Unit = { onAction(ExploreAction.Refresh) }
    val onOpenList: (GemSearchScope, String) -> Unit = { scope, title -> onAction(ExploreAction.OpenList(scope.toWalletSearchTag(), title)) }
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
                item { ExploreSearchField(onClick = onSearch) }
                when (val state = explore.state) {
                    GemLoadState.Loading -> item { GemListRowView(row = GemListRow.Loading, listPosition = ListPosition.Single) }
                    is GemLoadState.Error -> item { ExploreError(error = state.error, onTryAgain = onRefresh) }
                    GemLoadState.Data, GemLoadState.NoData -> exploreSections(explore.sections, onOpenList, onOpenAsset)
                }
            }
        }
    }
}

private fun LazyListScope.exploreSections(sections: List<GemExploreSection>, onOpenList: (GemSearchScope, String) -> Unit, onOpenAsset: (GemExploreAssetItem) -> Unit) {
    sections.forEach { section ->
        when (section) {
            is GemExploreSection.Markets -> item { ExploreMarkets(section.stats) }

            is GemExploreSection.Assets -> {
                item { ExploreListHeader(list = section.list, scope = section.scope, onOpenList = onOpenList) }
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
        }
    }
}

@Composable
private fun ExploreListHeader(list: GemExploreList, scope: GemSearchScope, onOpenList: (GemSearchScope, String) -> Unit) {
    val title = stringResource(list.titleRes())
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

@Preview
@Composable
private fun ExploreScenePreview() {
    WalletTheme {
        ExploreScene(
            explore = previewExplore(),
            isRefreshing = false,
            listState = rememberLazyListState(),
            onAction = {},
        )
    }
}

private fun previewExplore() = GemExplore(
    state = GemLoadState.Data,
    sections = listOf(
        GemExploreSection.Markets(
            stats = listOf(
                GemExploreStat.MarketCap(value = previewNumber(3_120_000_000_000.0, GemNumberUnit.Currency("USD"), GemNumberDisplay.Abbreviated), change = previewPercent(1.24, GemNumberNotation.PLAIN)),
                GemExploreStat.FearGreed(index = previewNumber(64.0, GemNumberUnit.Plain, GemNumberDisplay.Number(GemPrecision.Fraction(0, 0))), progress = 0.64),
                GemExploreStat.Volume(value = previewNumber(118_400_000_000.0, GemNumberUnit.Currency("USD"), GemNumberDisplay.Abbreviated), change = previewPercent(-3.8, GemNumberNotation.PLAIN)),
            ),
        ),
        GemExploreSection.Assets(
            list = GemExploreList.TRENDING,
            layout = GemExploreLayout.CARDS,
            scope = GemSearchScope.List("trending"),
            items = listOf(
                previewItem(Chain.Zcash, "Zcash", "ZEC", title = "ZEC", subtitle = previewPercent(18.42, GemNumberNotation.SIGNED)),
                previewItem(Chain.Solana, "Solana", "SOL", title = "SOL", subtitle = previewPercent(-1.86, GemNumberNotation.SIGNED)),
                previewItem(Chain.Bitcoin, "Bitcoin", "BTC", title = "BTC", subtitle = previewPercent(2.31, GemNumberNotation.SIGNED)),
                previewItem(Chain.Ethereum, "Ethereum", "ETH", title = "ETH", subtitle = previewPercent(0.84, GemNumberNotation.SIGNED)),
            ),
        ),
        GemExploreSection.Assets(
            list = GemExploreList.GAINERS,
            layout = GemExploreLayout.ROWS,
            scope = GemSearchScope.List("gainers"),
            items = listOf(
                previewItem(
                    Chain.Zcash,
                    "Zcash",
                    "ZEC",
                    title = "Zcash",
                    subtitle = previewNumber(895.54, GemNumberUnit.Currency("USD"), GemNumberDisplay.Number(GemPrecision.Fraction(2, 2)), GemValueTone.NEUTRAL),
                    subtitleExtra = previewPercent(18.42, GemNumberNotation.SIGNED),
                    trailing = previewNumber(14_600_000_000.0, GemNumberUnit.Currency("USD"), GemNumberDisplay.Abbreviated),
                ),
                previewItem(
                    Chain.Solana,
                    "Solana",
                    "SOL",
                    title = "Solana",
                    subtitle = previewNumber(142.10, GemNumberUnit.Currency("USD"), GemNumberDisplay.Number(GemPrecision.Fraction(2, 2)), GemValueTone.NEUTRAL),
                    subtitleExtra = previewPercent(7.15, GemNumberNotation.SIGNED),
                    trailing = previewNumber(68_200_000_000.0, GemNumberUnit.Currency("USD"), GemNumberDisplay.Abbreviated),
                ),
            ),
        ),
    ),
)

private fun previewNumber(value: Double, unit: GemNumberUnit, display: GemNumberDisplay, tone: GemValueTone = GemValueTone.PLAIN, notation: GemNumberNotation = GemNumberNotation.PLAIN) = GemFormattedNumber(
    value = value,
    unit = unit,
    display = display,
    notation = notation,
    tone = tone,
    rounding = GemNumberRounding.TO_NEAREST,
    exact = null,
)

private fun previewPercent(value: Double, notation: GemNumberNotation) = previewNumber(
    value = if (notation == GemNumberNotation.SIGNED) value else abs(value),
    unit = GemNumberUnit.Percent,
    display = GemNumberDisplay.Number(GemPrecision.Fraction(2, 2)),
    tone = if (value < 0) GemValueTone.NEGATIVE else GemValueTone.POSITIVE,
    notation = notation,
)

private fun previewItem(chain: Chain, name: String, symbol: String, title: String, subtitle: GemFormattedNumber, subtitleExtra: GemFormattedNumber? = null, trailing: GemFormattedNumber? = null) = GemExploreAssetItem(
    asset = Asset(id = AssetId(chain), name = name, symbol = symbol, decimals = 8u, type = AssetType.NATIVE).toGem(),
    row = GemAssetItemRow(
        icon = GemAssetIcon(image = GemAssetIconImage.Local(chain.string), badge = null, placeholder = symbol),
        title = title,
        titleExtra = null,
        subtitle = GemRowText(GemLocalizedText.Number(subtitle), subtitle.tone),
        subtitleExtra = subtitleExtra?.let { GemRowText(GemLocalizedText.Number(it), it.tone) },
        trailing = trailing?.let { GemAssetItemTrailing.Value(GemRowText(GemLocalizedText.Number(it), it.tone), null) } ?: GemAssetItemTrailing.None,
        masksBalance = false,
    ),
)
