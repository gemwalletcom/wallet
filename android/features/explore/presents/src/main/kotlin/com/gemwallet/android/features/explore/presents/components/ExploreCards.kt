package com.gemwallet.android.features.explore.presents.components

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import com.gemwallet.android.ui.theme.adaptivePadding
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingSmall

private const val VISIBLE_CARDS = 3

@Composable
internal fun <T> ExploreCards(items: List<T>, card: @Composable (item: T, modifier: Modifier) -> Unit) {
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
            items.forEach { item ->
                card(
                    item,
                    Modifier
                        .width(cardWidth)
                        .fillMaxHeight(),
                )
            }
        }
    }
}
