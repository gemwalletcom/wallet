package com.gemwallet.android.features.transfer.presents.confirm.components

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.AcquireAssetRequest
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.ConfirmErrorUIModel
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.GetAssetAction
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.InfoBottomSheet
import com.gemwallet.android.ui.components.InfoSheetEntity
import com.gemwallet.android.ui.components.list_item.WarningItem
import com.gemwallet.android.ui.models.ListPosition
import com.wallet.core.primitives.AssetId
import uniffi.gemstone.GemConfirmErrorInfo

@Composable
internal fun ConfirmErrorSheets(
    acquireRequest: AcquireAssetRequest?,
    presentedSheet: InfoSheetEntity?,
    onDismissBottomSheetInfo: () -> Unit,
    onDismissAcquire: () -> Unit,
    onGetAsset: (GetAssetAction, AssetId) -> Unit,
) {
    LaunchedEffect(acquireRequest) {
        val request = acquireRequest ?: return@LaunchedEffect
        onDismissBottomSheetInfo()
        if (!request.offersOptions) {
            onDismissAcquire()
            onGetAsset(GetAssetAction.Buy(request.buyAmount), request.asset.id)
        }
    }

    GetAssetSheet(
        asset = acquireRequest?.takeIf { it.offersOptions }?.asset,
        options = acquireRequest?.acquire?.options.orEmpty(),
        onDismiss = onDismissAcquire,
        onSelect = { option ->
            onDismissAcquire()
            acquireRequest?.let { onGetAsset(it.action(option), it.asset.id) }
        },
    )

    InfoBottomSheet(item = presentedSheet, onClose = onDismissBottomSheetInfo)
}

@Composable
internal fun ConfirmErrorItem(error: ConfirmErrorUIModel, onSelectError: (GemConfirmErrorInfo) -> Unit) {
    WarningItem(
        title = stringResource(R.string.errors_error_occurred),
        message = error.text,
        color = MaterialTheme.colorScheme.error,
        position = ListPosition.Single,
        onClick = error.sheet?.let { sheet -> { onSelectError(sheet) } },
    )
}
