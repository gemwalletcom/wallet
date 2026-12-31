package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.TextStyle
import com.gemwallet.android.model.text
import com.gemwallet.android.ui.components.NumericText
import com.gemwallet.android.ui.localization.directionTitleRes
import com.gemwallet.android.ui.localization.titleRes
import com.gemwallet.android.ui.style.color
import com.gemwallet.android.ui.style.directionIcon
import com.gemwallet.android.ui.theme.paddingHalfSmall
import uniffi.gemstone.GemExploreStat
import uniffi.gemstone.GemExploreStatContent
import uniffi.gemstone.GemFormattedNumber
import uniffi.gemstone.MarketMetric

@Composable
internal fun ExploreMarkets(stats: List<GemExploreStat>, onClick: (MarketMetric) -> Unit) {
    ExploreCards(items = stats) { stat, modifier ->
        ExploreCard(modifier = modifier, onClick = { onClick(stat.metric) }) {
            CardText(text = stringResource(stat.metric.titleRes()), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.secondary)
            when (val content = stat.content) {
                is GemExploreStatContent.Value -> StatValue(value = content.value, change = content.change)
                is GemExploreStatContent.Gauge -> FearGreedGauge(index = content.index, progress = content.progress)
            }
        }
    }
}

@Composable
private fun StatValue(value: GemFormattedNumber, change: GemFormattedNumber) {
    Column {
        CardText(text = value.text(), style = MaterialTheme.typography.titleMedium, color = value.tone.color())
        Row(
            horizontalArrangement = Arrangement.spacedBy(paddingHalfSmall),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            change.tone.directionIcon()?.let { icon ->
                Icon(
                    imageVector = icon,
                    contentDescription = change.tone.directionTitleRes()?.let { stringResource(it) },
                    tint = change.tone.color(),
                )
            }
            CardText(text = change.text(), style = MaterialTheme.typography.bodyMedium, color = change.tone.color())
        }
    }
}

@Composable
private fun CardText(text: String, style: TextStyle, color: Color) {
    NumericText(
        text = text,
        style = style,
        color = color,
        maxLines = 1,
        autoSize = cardAutoSize(style),
    )
}
