package com.gemwallet.android.ui.components

import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.list_item.walletSections
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.wallet.core.primitives.WalletId
import uniffi.gemstone.GemWalletSection

@Composable
fun SelectWalletSheet(isVisible: Boolean, walletSections: List<GemWalletSection>, selectedWalletId: WalletId?, onConfirm: (WalletId) -> Unit, onDismiss: () -> Unit) {
    var selected by remember(isVisible, selectedWalletId) { mutableStateOf(selectedWalletId) }
    ModalBottomSheet(
        isVisible = isVisible,
        onDismissRequest = onDismiss,
        title = stringResource(R.string.wallets_title),
        onConfirm = {
            selected?.let(onConfirm)
            onDismiss()
        },
        isConfirmEnabled = selected != null,
    ) {
        LazyColumn {
            walletSections(walletSections, selected?.id) { selected = WalletId(it) }
        }
    }
}
