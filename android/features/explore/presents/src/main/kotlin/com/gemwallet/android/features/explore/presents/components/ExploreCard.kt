package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.sp
import com.gemwallet.android.ui.theme.paddingHalfSmall
import com.gemwallet.android.ui.theme.paddingMiddle
import com.gemwallet.android.ui.theme.space12

private const val MINIMUM_TEXT_SCALE = 0.6f
private val cardShape = RoundedCornerShape(space12)

@Composable
internal fun ExploreCard(modifier: Modifier, onClick: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier = modifier
            .clip(cardShape)
            .background(MaterialTheme.colorScheme.background)
            .clickable(onClick = onClick)
            .padding(paddingMiddle),
        verticalArrangement = Arrangement.spacedBy(paddingHalfSmall),
        content = content,
    )
}

internal fun cardAutoSize(style: TextStyle) = TextAutoSize.StepBased(
    minFontSize = style.fontSize * MINIMUM_TEXT_SCALE,
    maxFontSize = style.fontSize,
    stepSize = 0.5.sp,
)
