package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.sp
import com.gemwallet.android.model.text
import com.gemwallet.android.ui.components.NumericText
import com.gemwallet.android.ui.localization.titleRes
import com.gemwallet.android.ui.style.color
import com.gemwallet.android.ui.style.directionGlyph
import com.gemwallet.android.ui.theme.adaptivePadding
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingSmall
import com.gemwallet.android.ui.theme.space2
import uniffi.gemstone.GemExploreStat
import uniffi.gemstone.GemFormattedNumber

@Composable
internal fun ExploreMarkets(stats: List<GemExploreStat>) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(IntrinsicSize.Min)
            .padding(horizontal = adaptivePadding(default = paddingDefault, compact = paddingSmall), vertical = paddingSmall),
        horizontalArrangement = Arrangement.spacedBy(paddingSmall),
    ) {
        stats.forEach { stat ->
            ExploreCard(
                modifier = Modifier
                    .weight(1f)
                    .fillMaxHeight(),
            ) {
                StatTitle(stringResource(stat.titleRes()))
                when (stat) {
                    is GemExploreStat.MarketCap -> StatValue(value = stat.value, change = stat.change)
                    is GemExploreStat.FearGreed -> FearGreedGauge(index = stat.index, progress = stat.progress)
                    is GemExploreStat.Volume -> StatValue(value = stat.value, change = stat.change)
                }
            }
        }
    }
}

@Composable
private fun StatTitle(title: String) {
    Text(
        text = title,
        color = MaterialTheme.colorScheme.secondary,
        style = MaterialTheme.typography.bodySmall,
        maxLines = 1,
        overflow = TextOverflow.Ellipsis,
    )
}

@Composable
private fun StatValue(value: GemFormattedNumber, change: GemFormattedNumber) {
    Column(verticalArrangement = Arrangement.spacedBy(space2)) {
        NumericText(
            text = value.text(),
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
            maxLines = 1,
            autoSize = TextAutoSize.StepBased(
                minFontSize = MaterialTheme.typography.titleSmall.fontSize,
                maxFontSize = MaterialTheme.typography.titleMedium.fontSize,
                stepSize = 1.sp,
            ),
        )
        NumericText(
            text = listOfNotNull(change.tone.directionGlyph(), change.text()).joinToString(" "),
            color = change.tone.color(),
            style = MaterialTheme.typography.bodySmall.copy(fontWeight = FontWeight.SemiBold),
            maxLines = 1,
        )
    }
}
