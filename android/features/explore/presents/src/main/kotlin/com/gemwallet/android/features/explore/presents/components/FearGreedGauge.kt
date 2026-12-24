package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import com.gemwallet.android.model.text
import com.gemwallet.android.ui.components.NumericText
import com.gemwallet.android.ui.style.color
import com.gemwallet.android.ui.theme.alpha20
import com.gemwallet.android.ui.theme.space6
import uniffi.gemstone.GemFormattedNumber
import kotlin.math.min

private const val GAUGE_ASPECT_RATIO = 2f
private const val GAUGE_START_ANGLE = 180f
private const val GAUGE_SWEEP_ANGLE = 180f
private val gaugeStrokeWidth = space6

@Composable
internal fun FearGreedGauge(index: GemFormattedNumber, progress: Double) {
    val trackColor = MaterialTheme.colorScheme.secondary.copy(alpha = alpha20)
    val color = index.tone.color()
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(GAUGE_ASPECT_RATIO),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            drawGaugeArc(color = trackColor, progress = 1f)
            drawGaugeArc(color = color, progress = progress.toFloat())
        }
        NumericText(
            text = index.text(),
            style = MaterialTheme.typography.titleMedium,
            maxLines = 1,
        )
    }
}

private fun DrawScope.drawGaugeArc(color: Color, progress: Float) {
    val strokeWidth = gaugeStrokeWidth.toPx()
    val radius = min(size.width / 2 - strokeWidth / 2, size.height - strokeWidth)
    val center = Offset(size.width / 2, size.height - strokeWidth / 2)
    drawArc(
        color = color,
        startAngle = GAUGE_START_ANGLE,
        sweepAngle = GAUGE_SWEEP_ANGLE * progress,
        useCenter = false,
        topLeft = Offset(center.x - radius, center.y - radius),
        size = Size(radius * 2, radius * 2),
        style = Stroke(width = strokeWidth, cap = StrokeCap.Round),
    )
}
