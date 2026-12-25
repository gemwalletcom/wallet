package com.gemwallet.android.features.wallet_connector.presents

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.features.wallet_connector.viewmodels.ConnectionProposalUIState
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.SelectWalletSheet
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.list_head.CenteredListHead
import com.gemwallet.android.ui.components.list_head.CenteredListHeadSubtitleLayout
import com.gemwallet.android.ui.components.list_item.ListItem
import com.gemwallet.android.ui.components.list_item.ListItemDefaults
import com.gemwallet.android.ui.components.list_item.ListItemImage
import com.gemwallet.android.ui.components.list_item.ListItemModel
import com.gemwallet.android.ui.components.list_item.ListItemSymbol
import com.gemwallet.android.ui.components.list_item.SubheaderItem
import com.gemwallet.android.ui.components.list_item.gemGroupRows
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.localization.titleRes
import com.gemwallet.android.ui.models.ButtonState
import com.gemwallet.android.ui.theme.paddingDefault
import uniffi.gemstone.GemConnectionProposal
import uniffi.gemstone.GemConnectionRow
import uniffi.gemstone.GemRowAction
import uniffi.gemstone.GemWalletSection

@Composable
internal fun ConnectionProposalScene(
    peer: GemConnectionRow,
    state: ConnectionProposalUIState,
    proposalRows: GemConnectionProposal,
    selectedWallet: com.wallet.core.primitives.Wallet?,
    availableWallets: List<com.wallet.core.primitives.Wallet>,
    availableWalletSections: List<GemWalletSection>,
    buttonState: ButtonState,
    onAction: (ConnectionProposalAction) -> Unit,
) {
    var isShowSelectWallets by rememberSaveable { mutableStateOf(false) }

    Scene(
        title = stringResource(id = R.string.wallet_connect_connect_title),
        backHandle = true,
        closeIcon = true,
        mainAction = {
            MainActionButton(
                title = stringResource(id = R.string.transfer_confirm),
                state = buttonState,
                onClick = { onAction(ConnectionProposalAction.Approve) },
            )
        },
        onClose = { onAction(ConnectionProposalAction.Reject) },
    ) { paddingValues ->
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = paddingValues.calculateBottomPadding() + paddingDefault),
        ) {
            item {
                CenteredListHead(
                    iconUrl = peer.iconUrl,
                    title = peer.title,
                    subtitle = peer.host.orEmpty(),
                    subtitleLayout = CenteredListHeadSubtitleLayout.Vertical,
                )
            }
            gemGroupRows(
                groups = proposalRows.sections,
                onSelect = if (state is ConnectionProposalUIState.Approving) null else ({ action -> if (action == GemRowAction.SelectWallet) isShowSelectWallets = true }),
            )
            item { SubheaderItem(R.string.wallet_connect_permissions_title) }
            itemsPositioned(proposalRows.permissions) { position, permission ->
                ListItem(
                    model = ListItemModel(title = stringResource(permission.titleRes()), image = ListItemImage.Symbol(ListItemSymbol.Check)),
                    listPosition = position,
                    minHeight = ListItemDefaults.plainMinHeight,
                )
            }
        }
    }

    SelectWalletSheet(
        isVisible = isShowSelectWallets,
        walletSections = availableWalletSections,
        selectedWalletId = selectedWallet?.id,
        onConfirm = { onAction(ConnectionProposalAction.SelectWallet(it)) },
        onDismiss = { isShowSelectWallets = false },
    )
}
