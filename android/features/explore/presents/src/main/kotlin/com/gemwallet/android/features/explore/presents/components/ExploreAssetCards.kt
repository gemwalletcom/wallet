package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.sp
import com.gemwallet.android.ui.components.NumericText
import com.gemwallet.android.ui.components.image.AssetIcon
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.style.color
import com.gemwallet.android.ui.theme.adaptivePadding
import com.gemwallet.android.ui.theme.iconSize
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingSmall
import com.gemwallet.android.ui.theme.space2
import com.gemwallet.android.ui.theme.space6
import uniffi.gemstone.GemExploreAssetItem

private const val VISIBLE_CARDS = 3
private const val MINIMUM_TEXT_SCALE = 0.6f

@Composable
internal fun ExploreAssetCards(items: List<GemExploreAssetItem>, onClick: (GemExploreAssetItem) -> Unit) {
    val sidePadding = adaptivePadding(default = paddingDefault, compact = paddingSmall)
    BoxWithConstraints(modifier = Modifier.fillMaxWidth()) {
        val cardWidth = (maxWidth - sidePadding * 2 - paddingSmall * (VISIBLE_CARDS - 1)) / VISIBLE_CARDS
        Row(
            modifier = Modifier
                .horizontalScroll(rememberScrollState())
                .height(IntrinsicSize.Min)
                .padding(horizontal = sidePadding, vertical = paddingSmall),
            horizontalArrangement = Arrangement.spacedBy(paddingSmall),
        ) {
            items.forEach { item -> ExploreAssetCard(item = item, width = cardWidth, onClick = onClick) }
        }
    }
}

@Composable
private fun ExploreAssetCard(item: GemExploreAssetItem, width: Dp, onClick: (GemExploreAssetItem) -> Unit) {
    val context = LocalContext.current
    ExploreCard(
        modifier = Modifier
            .width(width)
            .fillMaxHeight(),
        onClick = { onClick(item) },
    ) {
        Row(
            horizontalArrangement = Arrangement.spacedBy(space6),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            AssetIcon(item.row.icon, size = iconSize)
            Column(verticalArrangement = Arrangement.spacedBy(space2)) {
                val titleStyle = MaterialTheme.typography.bodyLarge
                Text(
                    text = item.row.title,
                    style = titleStyle,
                    fontWeight = FontWeight.SemiBold,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                    autoSize = cardAutoSize(titleStyle),
                )
                item.row.subtitle?.let { subtitle ->
                    val subtitleStyle = MaterialTheme.typography.bodySmall
                    NumericText(
                        text = subtitle.string(context),
                        color = subtitle.tone.color(),
                        style = subtitleStyle.copy(fontWeight = FontWeight.SemiBold),
                        maxLines = 1,
                        autoSize = cardAutoSize(subtitleStyle),
                    )
                }
            }
        }
    }
}

private fun cardAutoSize(style: TextStyle) = TextAutoSize.StepBased(
    minFontSize = style.fontSize * MINIMUM_TEXT_SCALE,
    maxFontSize = style.fontSize,
    stepSize = 0.5.sp,
)
