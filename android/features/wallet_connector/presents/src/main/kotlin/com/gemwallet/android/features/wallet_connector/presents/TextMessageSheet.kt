package com.gemwallet.android.features.wallet_connector.presents

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.gemwallet.android.ui.components.screen.SheetExpansion
import com.gemwallet.android.ui.components.textMessageBlocks
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.shareText
import com.gemwallet.android.ui.theme.paddingDefault

@Composable
internal fun TextMessageSheet(isVisible: Boolean, message: String, onDismissRequest: () -> Unit) {
    val context = LocalContext.current
    val blocks = remember(message) { textMessageBlocks(message) }
    val shareTitle = stringResource(R.string.common_share)
    ModalBottomSheet(
        isVisible = isVisible,
        expansion = SheetExpansion.Full,
        onDismissRequest = onDismissRequest,
        title = stringResource(R.string.sign_message_view_full_message),
        actions = {
            IconButton(onClick = { context.shareText(subject = null, text = message, chooserTitle = shareTitle) }) {
                Icon(AppIcons.Share, shareTitle)
            }
        },
    ) {
        LazyColumn(
            contentPadding = PaddingValues(paddingDefault),
        ) {
            items(blocks) { block ->
                Text(
                    modifier = Modifier.fillMaxWidth(),
                    text = block,
                )
            }
        }
    }
}
