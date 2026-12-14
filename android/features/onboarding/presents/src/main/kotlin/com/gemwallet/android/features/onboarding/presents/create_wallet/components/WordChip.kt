package com.gemwallet.android.features.onboarding.presents.create_wallet.components

import androidx.compose.animation.animateColorAsState
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.style.TextAlign
import com.gemwallet.android.ui.components.sensitiveData
import com.gemwallet.android.ui.theme.paddingHalfSmall
import com.gemwallet.android.ui.theme.paddingSmall
import com.gemwallet.android.ui.theme.space12

@Composable
internal fun WordChip(word: String, modifier: Modifier = Modifier, onClick: (String) -> Boolean) {
    val shakeController = rememberShakeController()
    val haptic = LocalHapticFeedback.current
    var isRejected by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(space12)
    val bgColor: Color by animateColorAsState(
        if (isRejected) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
        label = "Button color",
    )
    Surface(
        modifier = modifier
            .shake(shakeController)
            .clip(shape)
            .clickable {
                if (!onClick(word)) {
                    haptic.performHapticFeedback(HapticFeedbackType.Reject)
                    shakeController.shake(
                        ShakeConfig(
                            iterations = 2,
                            intensity = 1_000f,
                            rotateY = 10f,
                            translateX = 10f,
                        ),
                        onComplete = { isRejected = false },
                    )
                    isRejected = true
                }
            },
        shape = shape,
        color = bgColor,
    ) {
        Text(
            text = word,
            color = Color.White,
            textAlign = TextAlign.Center,
            maxLines = 1,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = paddingSmall, vertical = paddingHalfSmall)
                .testTag("word_option")
                .sensitiveData(),
        )
    }
}
