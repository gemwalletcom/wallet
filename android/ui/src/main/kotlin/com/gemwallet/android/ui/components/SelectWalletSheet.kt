package com.gemwallet.android.ui.components

import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.list_item.walletSections
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.wallet.core.primitives.WalletId
import uniffi.gemstone.GemWalletSection

@Composable
fun SelectWalletSheet(isVisible: Boolean, walletSections: List<GemWalletSection>, selectedWalletId: WalletId?, onSelect: (WalletId) -> Unit, onDismiss: () -> Unit) {
    ModalBottomSheet(
        isVisible = isVisible,
        onDismissRequest = onDismiss,
        title = stringResource(R.string.wallets_title),
    ) {
        LazyColumn {
            walletSections(walletSections, selectedWalletId?.id) {
                onSelect(WalletId(it))
                onDismiss()
            }
        }
    }
}
