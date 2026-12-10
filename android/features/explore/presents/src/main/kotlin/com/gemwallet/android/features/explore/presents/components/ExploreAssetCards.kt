package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import com.gemwallet.android.ui.components.NumericText
import com.gemwallet.android.ui.components.image.AssetIcon
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.style.color
import com.gemwallet.android.ui.theme.adaptivePadding
import com.gemwallet.android.ui.theme.iconSize
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingHalfSmall
import com.gemwallet.android.ui.theme.paddingSmall
import uniffi.gemstone.GemExploreAssetItem

private const val VISIBLE_CARDS = 3

@Composable
internal fun ExploreAssetCards(items: List<GemExploreAssetItem>, onClick: (GemExploreAssetItem) -> Unit) {
    val sidePadding = adaptivePadding(default = paddingDefault, compact = paddingSmall)
    BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
        val cardWidth = (maxWidth - sidePadding * 2 - paddingSmall * (VISIBLE_CARDS - 1)) / VISIBLE_CARDS
        LazyRow(
            contentPadding = PaddingValues(horizontal = sidePadding, vertical = paddingSmall),
            horizontalArrangement = Arrangement.spacedBy(paddingSmall),
        ) {
            items(items) { item -> ExploreAssetCard(item = item, width = cardWidth, onClick = onClick) }
        }
    }
}

@Composable
private fun ExploreAssetCard(item: GemExploreAssetItem, width: Dp, onClick: (GemExploreAssetItem) -> Unit) {
    val context = LocalContext.current
    ExploreCard(
        modifier = Modifier.width(width),
        onClick = { onClick(item) },
    ) {
        AssetIcon(item.row.icon, size = iconSize)
        Column(verticalArrangement = Arrangement.spacedBy(paddingHalfSmall)) {
            Text(
                text = item.row.title,
                style = MaterialTheme.typography.bodyLarge,
                fontWeight = FontWeight.SemiBold,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
            item.row.subtitle?.let { subtitle ->
                NumericText(
                    text = subtitle.string(context),
                    color = subtitle.tone.color(),
                    style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.SemiBold),
                    maxLines = 1,
                )
            }
        }
    }
}
