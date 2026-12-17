package com.gemwallet.android.features.support.presents

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.gemwallet.android.ui.components.image.RemoveButton
import com.gemwallet.android.ui.components.list_item.transaction.TransactionItem
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.theme.adaptivePadding
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingSmall
import uniffi.gemstone.GemSupportAttachmentRow
import kotlin.math.sqrt

private val removeButtonSize = 48.dp
private val cardTopPadding = 8.dp
private val cardCornerRadius = 16.dp
private val cardCornerInset = cardCornerRadius * (1 - 1 / sqrt(2f))

@Composable
internal fun SupportAttachmentView(row: GemSupportAttachmentRow, onRemove: () -> Unit) {
    val sidePadding = adaptivePadding(default = paddingDefault, compact = paddingSmall)
    Box(modifier = Modifier.fillMaxWidth().padding(top = paddingSmall)) {
        when (row) {
            is GemSupportAttachmentRow.Transaction -> TransactionItem(data = row.row, listPosition = ListPosition.Single, onClick = null)
        }
        RemoveButton(
            onClick = onRemove,
            modifier = Modifier
                .align(Alignment.TopEnd)
                .size(removeButtonSize)
                .offset(x = removeButtonSize / 2 - sidePadding - cardCornerInset, y = cardTopPadding + cardCornerInset - removeButtonSize / 2),
        )
    }
}
