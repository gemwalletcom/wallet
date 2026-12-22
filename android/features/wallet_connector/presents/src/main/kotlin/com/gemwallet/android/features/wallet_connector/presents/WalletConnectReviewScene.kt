package com.gemwallet.android.features.wallet_connector.presents

import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.features.wallet_connector.viewmodels.models.WalletConnectReviewModel
import com.gemwallet.android.model.AuthRequest
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.list_head.CenteredListHead
import com.gemwallet.android.ui.components.list_head.CenteredListHeadSubtitleLayout
import com.gemwallet.android.ui.components.list_head.ValueListHead
import com.gemwallet.android.ui.components.list_item.GemListRowView
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.components.simulation.simulationPayloadFieldsContent
import com.gemwallet.android.ui.components.textMessageContent
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.models.ButtonState
import com.gemwallet.android.ui.requestAuth
import com.gemwallet.android.ui.theme.paddingDefault
import com.wallet.core.primitives.ChainAddress

@Composable
internal fun WalletConnectReviewScene(model: WalletConnectReviewModel, buttonState: ButtonState, details: LazyListScope.() -> Unit, onAction: (WalletConnectReviewAction) -> Unit) {
    val context = LocalContext.current
    var sheetType by rememberSaveable { mutableStateOf<WalletConnectReviewSheetType?>(null) }
    val openAddress = { address: String ->
        sheetType = null
        onAction(WalletConnectReviewAction.OpenAddress(ChainAddress(model.chain, address)))
    }

    Scene(
        title = model.title.string(context),
        backHandle = true,
        closeIcon = true,
        mainAction = {
            MainActionButton(
                title = stringResource(id = R.string.transfer_confirm),
                state = buttonState,
            ) {
                context.requestAuth(AuthRequest.Confirmation) {
                    onAction(WalletConnectReviewAction.Approve)
                }
            }
        },
        onClose = { onAction(WalletConnectReviewAction.Reject) },
    ) { paddingValues ->
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(bottom = paddingValues.calculateBottomPadding() + paddingDefault),
        ) {
            val header = model.header
            if (header == null) {
                item {
                    CenteredListHead(
                        iconUrl = model.icon,
                        title = model.name,
                        subtitle = model.uri,
                        subtitleLayout = CenteredListHeadSubtitleLayout.Vertical,
                    )
                }
            } else {
                item { ValueListHead(header = header) }
            }
            details()
            itemsPositioned(model.warnings) { position, row -> GemListRowView(row = row, listPosition = position) }
            if (model.hasPayload) {
                val hasDetails = model.secondaryPayloadFields.isNotEmpty()
                simulationPayloadFieldsContent(
                    fields = model.primaryPayloadFields,
                    onAddressClick = openAddress,
                    actionTitle = if (hasDetails) R.string.common_details else R.string.sign_message_view_full_message,
                    onActionClick = { sheetType = if (hasDetails) WalletConnectReviewSheetType.Details else WalletConnectReviewSheetType.FullMessage },
                )
            } else {
                textMessageContent(model.message)
            }
        }
    }

    SignMessagePayloadDetailsSheet(
        isVisible = sheetType == WalletConnectReviewSheetType.Details,
        primaryFields = model.primaryPayloadFields,
        secondaryFields = model.secondaryPayloadFields,
        onAddressClick = openAddress,
        onViewFullMessage = { sheetType = WalletConnectReviewSheetType.FullMessage },
        onDismissRequest = { sheetType = null },
        viewFullMessageListItem = model.viewFullMessageListItem,
    )
    TextMessageSheet(
        isVisible = sheetType == WalletConnectReviewSheetType.FullMessage,
        message = model.message,
        onDismissRequest = { sheetType = null },
    )
}

private enum class WalletConnectReviewSheetType {
    Details,
    FullMessage,
}
