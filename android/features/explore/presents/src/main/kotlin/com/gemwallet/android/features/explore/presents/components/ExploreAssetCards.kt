package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import com.gemwallet.android.ui.components.image.AssetIcon
import com.gemwallet.android.ui.components.list_item.AssetItemSubtitle
import com.gemwallet.android.ui.components.list_item.AssetItemTitle
import com.gemwallet.android.ui.theme.iconSize
import com.gemwallet.android.ui.theme.space6
import uniffi.gemstone.GemExploreAssetItem

@Composable
internal fun ExploreAssetCards(items: List<GemExploreAssetItem>, onClick: (GemExploreAssetItem) -> Unit) {
    ExploreCards(items = items) { item, modifier ->
        ExploreAssetCard(item = item, onClick = { onClick(item) }, modifier = modifier)
    }
}

@Composable
private fun ExploreAssetCard(item: GemExploreAssetItem, onClick: () -> Unit, modifier: Modifier) {
    ExploreCard(
        modifier = modifier,
        onClick = onClick,
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(space6),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AssetIcon(item.row.icon, size = iconSize)
            Column {
                AssetItemTitle(item.row, autoSize = cardAutoSize(MaterialTheme.typography.titleMedium))
                AssetItemSubtitle(item.row, autoSize = cardAutoSize(MaterialTheme.typography.bodyMedium))
            }
        }
    }
}
