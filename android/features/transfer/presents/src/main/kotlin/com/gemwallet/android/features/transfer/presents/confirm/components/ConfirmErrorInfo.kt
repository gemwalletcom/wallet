package com.gemwallet.android.features.transfer.presents.confirm.components

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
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

@Composable
internal fun ConfirmErrorInfo(
    error: ConfirmErrorUIModel?,
    acquireRequest: AcquireAssetRequest?,
    presentedSheet: InfoSheetEntity?,
    onDismissBottomSheetInfo: () -> Unit,
    onDismissAcquire: () -> Unit,
    onGetAsset: (GetAssetAction, AssetId) -> Unit,
) {
    var isShowInfoSheet by rememberSaveable { mutableStateOf(false) }
    var info by remember { mutableStateOf(error?.info) }
    if (error != null) info = error.info

    LaunchedEffect(acquireRequest) {
        val request = acquireRequest ?: return@LaunchedEffect
        isShowInfoSheet = false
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

    InfoBottomSheet(item = presentedSheet ?: info.takeIf { isShowInfoSheet }) {
        isShowInfoSheet = false
        onDismissBottomSheetInfo()
    }

    error ?: return

    WarningItem(
        title = stringResource(R.string.errors_error_occurred),
        message = error.text,
        color = MaterialTheme.colorScheme.error,
        position = ListPosition.Single,
        onClick = error.info?.let { { isShowInfoSheet = true } },
    )
}
