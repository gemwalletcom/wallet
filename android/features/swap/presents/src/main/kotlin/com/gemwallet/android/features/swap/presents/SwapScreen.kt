package com.gemwallet.android.features.swap.presents

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.domains.confirm.ConfirmTransferInput
import com.gemwallet.android.domains.swap.SwapItemType
import com.gemwallet.android.features.swap.presents.dialogs.PriceImpactWarningDialog
import com.gemwallet.android.features.swap.viewmodels.SwapViewModel
import com.gemwallet.android.ui.ObserveStartedState
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.InfoBottomSheet
import com.gemwallet.android.ui.components.dialog.ErrorDialog
import com.gemwallet.android.ui.components.infoSheet
import com.gemwallet.android.ui.components.swap.SwapDetailsBottomSheet
import com.gemwallet.android.ui.components.swap.SwapSlippageBottomSheet
import com.gemwallet.android.ui.localization.text
import com.wallet.core.primitives.AssetId

@Composable
fun SwapScreen(
    select: SwapItemType?,
    selectedAssetId: AssetId?,
    viewModel: SwapViewModel = hiltViewModel(),
    onSelectionConsumed: () -> Unit,
    onSelect: (select: SwapItemType, payAssetId: AssetId?, receiveAssetId: AssetId?) -> Unit,
    onConfirm: (ConfirmTransferInput) -> Unit,
    onCancel: () -> Unit,
) {
    val infoSheet by viewModel.infoSheet.collectAsStateWithLifecycle()
    InfoBottomSheet(item = infoSheet?.infoSheet(), onClose = { viewModel.infoSheet.value = null })
    val pay by viewModel.payAsset.collectAsStateWithLifecycle()
    val receive by viewModel.receiveAsset.collectAsStateWithLifecycle()
    val viewState by viewModel.viewState.collectAsStateWithLifecycle()
    val selectedSlippage by viewModel.selectedSlippage.collectAsStateWithLifecycle()
    val priceImpactConfirmation by viewModel.priceImpactConfirmation.collectAsStateWithLifecycle()
    val quoteDataError by viewModel.quoteDataError.collectAsStateWithLifecycle()
    val confirmInput by viewModel.confirmInput.collectAsStateWithLifecycle()

    var isShowDetails by rememberSaveable { mutableStateOf(false) }

    ObserveStartedState(viewModel::setRefreshEnabled)

    LaunchedEffect(confirmInput) {
        confirmInput?.let {
            onConfirm(it)
            viewModel.onConfirmOpened()
        }
    }

    LaunchedEffect(select, selectedAssetId) {
        select ?: return@LaunchedEffect
        selectedAssetId?.let { viewModel.onSelect(select, it) }
        onSelectionConsumed()
    }

    SwapScene(
        viewState = viewState,
        pay = pay,
        receive = receive,
        payValue = viewModel.payValue,
        showsSlippageIndicator = selectedSlippage != null,
        onAction = { action ->
            when (action) {
                is SwapAction.SelectAsset -> onSelect(action.type, pay?.asset?.id, receive?.asset?.id)

                is SwapAction.SelectPercent -> viewModel.onSelectPercent(action.percent)

                SwapAction.SwitchAssets -> viewModel.switchSwap()

                SwapAction.ShowDetails -> isShowDetails = true

                SwapAction.Slippage -> if (!viewState.isTransferLoading) {
                    viewModel.openSlippage()
                }

                SwapAction.Swap -> viewModel.onPrimaryAction()

                SwapAction.Cancel -> onCancel()
            }
        },
    )

    PriceImpactWarningDialog(
        isVisible = priceImpactConfirmation != null,
        priceImpact = priceImpactConfirmation?.priceImpact,
        asset = pay?.asset,
        onDismiss = viewModel::dismissPriceImpactConfirmation,
        onContinue = { priceImpactConfirmation?.let { confirmation -> viewModel.swap(confirmation.quote) } },
    )

    ErrorDialog(
        message = quoteDataError?.text(LocalContext.current),
        onDismiss = viewModel::dismissQuoteError,
        title = stringResource(R.string.errors_error_occurred),
    )

    val detailsState by viewModel.detailsState.collectAsStateWithLifecycle()
    SwapDetailsBottomSheet(
        isVisible = isShowDetails,
        details = detailsState.details,
        quotesState = detailsState.quotesState,
        providers = detailsState.providers,
        pendingProviders = detailsState.pendingProviders,
        isProviderSelectable = detailsState.allowsProviderSelection,
        onDismiss = {
            isShowDetails = false
            viewModel.closeDetails()
        },
        onProviderSelect = if (!detailsState.isTransferLoading) viewModel::selectProvider else null,
        onConfirm = {
            isShowDetails = false
            viewModel.confirmDetails()
        },
    )

    val slippage by viewModel.slippage.collectAsStateWithLifecycle()
    SwapSlippageBottomSheet(
        state = slippage,
        onAuto = viewModel::onSlippageAuto,
        onInput = viewModel::onSlippageInput,
        onConfirm = viewModel::confirmSlippage,
        onDismiss = viewModel::closeSlippage,
    )
}
