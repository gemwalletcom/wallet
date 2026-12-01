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
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.gemwallet.android.model.text
import com.gemwallet.android.ui.components.NumericText
import com.gemwallet.android.ui.theme.alpha20
import com.gemwallet.android.ui.theme.pendingColor
import uniffi.gemstone.GemFormattedNumber
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

private const val GAUGE_ASPECT_RATIO = 2f
private const val GAUGE_START_ANGLE = 180f
private const val GAUGE_SWEEP_ANGLE = 180f
private val gaugeStrokeWidth = 6.dp
private val gaugeKnobRadius = 6.dp
private val gaugeKnobBorder = 1.dp
private val gaugeYellow = Color(0xFFFFCC00)
private val gaugeKnobBorderColor = Color.Black.copy(alpha = alpha20)

@Composable
internal fun FearGreedGauge(index: GemFormattedNumber, progress: Double) {
    val colors = listOf(MaterialTheme.colorScheme.error, pendingColor, gaugeYellow, MaterialTheme.colorScheme.tertiary)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .aspectRatio(GAUGE_ASPECT_RATIO),
        contentAlignment = Alignment.BottomCenter,
    ) {
        Canvas(modifier = Modifier.fillMaxSize()) {
            val knobRadius = gaugeKnobRadius.toPx()
            val inset = maxOf(gaugeStrokeWidth.toPx() / 2, knobRadius)
            val radius = min(size.width / 2 - inset, size.height - 2 * inset)
            val center = Offset(size.width / 2, size.height - inset)
            drawArc(
                brush = Brush.horizontalGradient(colors = colors, startX = center.x - radius, endX = center.x + radius),
                startAngle = GAUGE_START_ANGLE,
                sweepAngle = GAUGE_SWEEP_ANGLE,
                useCenter = false,
                topLeft = Offset(center.x - radius, center.y - radius),
                size = Size(radius * 2, radius * 2),
                style = Stroke(width = gaugeStrokeWidth.toPx(), cap = StrokeCap.Round),
            )
            val angle = PI * (1 + progress)
            val knob = Offset(center.x + radius * cos(angle).toFloat(), center.y + radius * sin(angle).toFloat())
            drawCircle(color = Color.White, radius = knobRadius, center = knob)
            drawCircle(color = gaugeKnobBorderColor, radius = knobRadius, center = knob, style = Stroke(width = gaugeKnobBorder.toPx()))
        }
        NumericText(
            text = index.text(),
            style = MaterialTheme.typography.titleMedium.copy(fontWeight = FontWeight.Bold),
            maxLines = 1,
        )
    }
}
