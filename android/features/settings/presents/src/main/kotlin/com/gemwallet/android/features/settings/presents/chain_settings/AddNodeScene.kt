package com.gemwallet.android.features.settings.presents.chain_settings

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.MutableState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.AppUrl
import com.gemwallet.android.features.qr_scanner.presents.QRScannerModal
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.GemTextField
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.clipboard.rememberClipboard
import com.gemwallet.android.ui.components.fields.TransferTextFieldActions
import com.gemwallet.android.ui.components.keyboardFollowsFocus
import com.gemwallet.android.ui.components.list_item.ChainItem
import com.gemwallet.android.ui.components.list_item.ListItem
import com.gemwallet.android.ui.components.list_item.ListItemModel
import com.gemwallet.android.ui.components.list_item.SubheaderItem
import com.gemwallet.android.ui.components.list_item.WarningItem
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.localization.stringRes
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.models.buttonState
import com.gemwallet.android.ui.open
import com.gemwallet.android.ui.theme.Spacer16
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.QRScanType
import uniffi.gemstone.DocsUrl
import uniffi.gemstone.GemAddNodePhase
import uniffi.gemstone.GemAddNodeViewState
import uniffi.gemstone.GemNodeCheckRow
import uniffi.gemstone.GemNodeSyncState
import uniffi.gemstone.chainRow

@Composable
internal fun AddNodeScene(chain: Chain, state: GemAddNodeViewState, url: MutableState<String>, onAction: (AddNodeAction) -> Unit) {
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    var isShowQRScan by rememberSaveable { mutableStateOf(false) }
    val phase = state.phase

    BackHandler {
        onAction(AddNodeAction.Cancel)
    }

    Scene(
        title = stringResource(id = R.string.nodes_import_node_title),
        mainAction = {
            MainActionButton(
                title = stringResource(id = R.string.wallet_import_action),
                state = buttonState(enabled = state.canImport, loading = phase is GemAddNodePhase.Checking),
            ) {
                onAction(AddNodeAction.Add)
            }
        },
        onClose = { onAction(AddNodeAction.Cancel) },
    ) {
        SubheaderItem(R.string.transfer_network)
        ChainItem(
            row = chainRow(chain.string),
            listPosition = ListPosition.Single,
            onClick = null,
        )
        UrlField(
            value = url,
            error = state.urlError?.text(context).orEmpty(),
            onValueChange = { onAction(AddNodeAction.UrlChange) },
            onQRScan = {
                isShowQRScan = true
            },
        )
        (phase as? GemAddNodePhase.Failed)?.let {
            WarningItem(
                title = stringResource(R.string.errors_error_occurred),
                message = it.error.text(context),
                color = MaterialTheme.colorScheme.error,
                position = ListPosition.Single,
                onClick = { uriHandler.open(context, AppUrl.docs(DocsUrl.CustomNodeRefused)) },
            )
        }
        Spacer16()
        (phase as? GemAddNodePhase.Ready)?.rows.orEmpty().forEach { NodeCheckRow(it) }
        if (state.showsWarning) {
            ListItem(
                model = ListItemModel(title = stringResource(R.string.asset_verification_warning_title), titleExtra = stringResource(R.string.nodes_import_node_warning_message)),
                listPosition = ListPosition.Single,
            )
        }
    }

    QRScannerModal(
        isVisible = isShowQRScan,
        scanType = QRScanType.Url,
        onDismissRequest = { isShowQRScan = false },
        onResult = {
            isShowQRScan = false
            url.value = it.trim()
            onAction(AddNodeAction.UrlChange)
        },
    )
}

@Composable
private fun UrlField(value: MutableState<String> = mutableStateOf(""), error: String = "", onValueChange: () -> Unit, onQRScan: () -> Unit) {
    val clipboard = rememberClipboard()
    GemTextField(
        modifier = Modifier
            .fillMaxWidth()
            .keyboardFollowsFocus(),
        value = value.value,
        singleLine = true,
        label = stringResource(R.string.common_url),
        error = error,
        onValueChange = { newValue ->
            value.value = newValue
            onValueChange()
        },
        trailing = {
            TransferTextFieldActions(
                value = value.value,
                paste = {
                    value.value = clipboard.paste()?.trim() ?: return@TransferTextFieldActions
                    onValueChange()
                },
                onClean = {
                    value.value = ""
                    onValueChange()
                },
                qrScanner = onQRScan,
            )
        },
    )
}

@Composable
private fun NodeCheckRow(row: GemNodeCheckRow) {
    val context = LocalContext.current
    val isInSync = (row as? GemNodeCheckRow.InSync)?.state?.let { it == GemNodeSyncState.IN_SYNC }
    ListItem(
        model = ListItemModel(title = stringResource(row.stringRes()), subtitle = row.text(context).takeIf { row !is GemNodeCheckRow.InSync }),
        listPosition = ListPosition.Middle,
        accessory = isInSync?.let {
            {
                Icon(
                    imageVector = if (it) AppIcons.CheckCircleOutlined else AppIcons.Cancel,
                    tint = if (it) MaterialTheme.colorScheme.tertiary else MaterialTheme.colorScheme.error,
                    contentDescription = "",
                )
            }
        },
    )
}
