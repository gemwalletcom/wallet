package com.gemwallet.android.features.transfer.presents.confirm

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.domains.confirm.ConfirmTransferInput
import com.gemwallet.android.ext.toAssetId
import com.gemwallet.android.ext.toChain
import com.gemwallet.android.features.transfer.presents.confirm.components.ConfirmErrorItem
import com.gemwallet.android.features.transfer.presents.confirm.components.ConfirmErrorSheets
import com.gemwallet.android.features.transfer.presents.confirm.components.FeeDetails
import com.gemwallet.android.features.transfer.presents.confirm.components.confirmBalanceChangesContent
import com.gemwallet.android.features.transfer.viewmodels.confirm.ConfirmTransferViewModel
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.GetAssetAction
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.listItem
import com.gemwallet.android.features.transfer.viewmodels.confirm.models.verificationListItem
import com.gemwallet.android.model.AuthRequest
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.InfoBottomSheet
import com.gemwallet.android.ui.components.RefreshOnTimer
import com.gemwallet.android.ui.components.WebView
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.dialog.ErrorDialog
import com.gemwallet.android.ui.components.infoSheet
import com.gemwallet.android.ui.components.list_head.TransactionListHead
import com.gemwallet.android.ui.components.list_item.GemListRowView
import com.gemwallet.android.ui.components.list_item.ListItem
import com.gemwallet.android.ui.components.list_item.ListItemModel
import com.gemwallet.android.ui.components.list_item.property.AddressPropertyItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.perpetual.PerpetualDetailsBottomSheet
import com.gemwallet.android.ui.components.perpetual.PerpetualDetailsSummaryItem
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.gemwallet.android.ui.components.screen.PullToRefreshBox
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.components.screen.SheetExpansion
import com.gemwallet.android.ui.components.simulation.simulationPayloadDetailsContent
import com.gemwallet.android.ui.components.simulation.simulationPayloadFieldsContent
import com.gemwallet.android.ui.components.swap.SwapDetailsBottomSheet
import com.gemwallet.android.ui.components.swap.SwapDetailsSummaryItem
import com.gemwallet.android.ui.components.textMessageContent
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.localization.label
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.models.actions.CancelAction
import com.gemwallet.android.ui.models.actions.FinishConfirmAction
import com.gemwallet.android.ui.models.buttonState
import com.gemwallet.android.ui.requestAuth
import com.gemwallet.android.ui.style.icon
import com.gemwallet.android.ui.theme.paddingDefault
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.ChainAddress
import uniffi.gemstone.GemButtonState
import uniffi.gemstone.GemConfirmButton
import uniffi.gemstone.GemConfirmButtonKind
import uniffi.gemstone.GemConfirmDetails
import uniffi.gemstone.GemConfirmRowContent
import uniffi.gemstone.GemConfirmRowLink
import uniffi.gemstone.GemConfirmSection
import uniffi.gemstone.GemInfoTopic
import uniffi.gemstone.GemKeystoreAuthentication
import uniffi.gemstone.SimulationResult

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ConfirmTransferScreen(
    input: ConfirmTransferInput? = null,
    simulationResult: SimulationResult? = null,
    finishAction: FinishConfirmAction,
    cancelAction: CancelAction,
    onGetAsset: (GetAssetAction, AssetId) -> Unit,
    paymentAsset: AssetId? = null,
    onPaymentAssetConsumed: () -> Unit = {},
    onSelectPaymentAsset: (List<AssetId>) -> Unit = {},
    onOpenAddress: (ChainAddress) -> Unit,
    handleSystemBack: Boolean = false,
    viewModel: ConfirmTransferViewModel = hiltViewModel(),
) {
    val refreshIntervalMillis by viewModel.refreshIntervalMillis.collectAsStateWithLifecycle()
    RefreshOnTimer(refreshIntervalMillis) {
        viewModel.refresh()
    }

    val context = LocalContext.current
    val snapshot by viewModel.snapshot.collectAsStateWithLifecycle()
    val viewState = snapshot?.viewState
    val sections = viewState?.sections.orEmpty()
    val button = viewState?.button ?: loadingButton
    val payloadChain by viewModel.payloadChain.collectAsStateWithLifecycle()
    val acquireRequest by viewModel.acquireRequest.collectAsStateWithLifecycle()
    val executeErrorText by viewModel.executeErrorText.collectAsStateWithLifecycle()
    val isVerificationFailed by viewModel.isVerificationFailed.collectAsStateWithLifecycle()
    val isExternalRequest by viewModel.isExternalRequest.collectAsStateWithLifecycle()
    val isVerificationVisible by viewModel.isVerificationVisible.collectAsStateWithLifecycle()

    val payload = sections.filterIsInstance<GemConfirmSection.Payload>().firstOrNull()
    val details = sections.filterIsInstance<GemConfirmSection.Details>().flatMap { it.rows }.filterIsInstance<GemConfirmRowContent.Details>().firstOrNull()?.details
    var showSelectTxSpeed by rememberSaveable { mutableStateOf(false) }
    var showSimulationDetails by rememberSaveable { mutableStateOf(false) }
    var isVerificationInfoVisible by rememberSaveable { mutableStateOf(false) }
    var showDetails by rememberSaveable(input) { mutableStateOf(false) }
    val openPayloadAddress = payloadChain?.let { chain ->
        { address: String ->
            showSimulationDetails = false
            onOpenAddress(ChainAddress(chain, address))
        }
    }
    val presentedErrorSheet by viewModel.presentedErrorSheet.collectAsStateWithLifecycle()
    val sentTransactionHash by viewModel.sentTransactionHash.collectAsStateWithLifecycle()
    val haptic = LocalHapticFeedback.current

    LaunchedEffect(sentTransactionHash) {
        sentTransactionHash?.let {
            haptic.performHapticFeedback(HapticFeedbackType.Confirm)
            viewModel.onSentHandled()
            finishAction(it)
        }
    }

    LaunchedEffect(executeErrorText) {
        if (executeErrorText != null) {
            haptic.performHapticFeedback(HapticFeedbackType.Reject)
        }
    }

    LaunchedEffect(input, simulationResult) {
        if (input == null) {
            cancelAction()
            return@LaunchedEffect
        }
        viewModel.init(input.data, simulationResult, input.wallet)
    }

    LaunchedEffect(paymentAsset) {
        val assetId = paymentAsset ?: return@LaunchedEffect
        viewModel.changePaymentAsset(assetId)
        onPaymentAssetConsumed()
    }

    BackHandler(handleSystemBack) {
        cancelAction()
    }

    Scene(
        title = viewState?.title?.string().orEmpty(),
        closeIcon = isExternalRequest,
        onClose = { cancelAction() },
        mainAction = {
            MainActionButton(
                title = button.kind.label(context),
                state = button.state.buttonState(),
                icon = button.icon.icon(),
                onClick = {
                    snapshot?.let {
                        viewModel.confirm(it.revision) { onCancel, onSuccess -> context.requestAuth(AuthRequest.Confirmation, onCancel, onSuccess) }
                    }
                },
            )
        },
    ) { paddingValues ->
        PullToRefreshBox(isRefreshing = false, onRefresh = viewModel::reload) {
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                contentPadding = PaddingValues(bottom = paddingValues.calculateBottomPadding() + paddingDefault),
            ) {
                sections.forEach { section ->
                    when (section) {
                        GemConfirmSection.Header -> {
                            item {
                                snapshot?.header?.let { header ->
                                    Box(
                                        modifier = if (header.isReserved) {
                                            Modifier
                                                .fillMaxWidth()
                                                .alpha(0f)
                                                .clearAndSetSemantics { }
                                        } else {
                                            Modifier
                                        },
                                    ) {
                                        TransactionListHead(header.header)
                                    }
                                }
                            }
                        }

                        is GemConfirmSection.Notice -> item { GemListRowView(row = section.row, listPosition = ListPosition.Single) }

                        is GemConfirmSection.Details -> {
                            itemsIndexed(section.rows) { index, row ->
                                val listPosition = ListPosition.getPosition(index, section.rows.size)
                                when (row) {
                                    is GemConfirmRowContent.Row -> GemListRowView(row = row.row, listPosition = listPosition)

                                    is GemConfirmRowContent.Recipient -> AddressPropertyItem(
                                        row = row.row,
                                        listPosition = listPosition,
                                        onClick = { onOpenAddress(ChainAddress(row.row.chain.toChain(), row.row.address)) },
                                    )

                                    is GemConfirmRowContent.PaymentAsset -> ConfirmLinkItem(
                                        model = ListItemModel(title = row.title.text(context), subtitle = row.symbol),
                                        listPosition = listPosition,
                                        link = row.link,
                                        onClick = { onSelectPaymentAsset(row.assetIds.mapNotNull { it.toAssetId() }) },
                                    )

                                    is GemConfirmRowContent.Details -> ConfirmDetailsRow(
                                        item = row.details,
                                        listPosition = listPosition,
                                        onClick = { showDetails = true },
                                    )
                                }
                            }
                        }

                        is GemConfirmSection.Message -> textMessageContent(section.text)

                        is GemConfirmSection.Warnings -> itemsPositioned(section.rows) { position, row -> GemListRowView(row = row, listPosition = position) }

                        is GemConfirmSection.Payload -> simulationPayloadFieldsContent(
                            fields = section.primary,
                            onAddressClick = openPayloadAddress,
                            onActionClick = section.secondary
                                .takeIf { it.isNotEmpty() }
                                ?.let { { showSimulationDetails = true } },
                        )

                        is GemConfirmSection.BalanceChanges -> confirmBalanceChangesContent(section.rows)

                        GemConfirmSection.NetworkFee -> item {
                            viewState?.feeRow?.let { row ->
                                ConfirmLinkItem(
                                    model = row.listItem(context),
                                    listPosition = ListPosition.Single,
                                    link = row.link,
                                    onClick = { showSelectTxSpeed = true },
                                )
                            }
                        }

                        GemConfirmSection.Verification -> item {
                            ConfirmLinkItem(
                                model = verificationListItem(context),
                                listPosition = ListPosition.Single,
                                link = GemConfirmRowLink.ENABLED,
                                onClick = viewModel::showVerification,
                            )
                        }

                        is GemConfirmSection.Error -> item {
                            ConfirmErrorItem(text = section.error.display().text(context), info = section.info, onSelectError = viewModel::showErrorSheet)
                        }
                    }
                }
            }
        }

        ConfirmErrorSheets(
            acquireRequest = acquireRequest,
            presentedSheet = presentedErrorSheet,
            onDismissBottomSheetInfo = viewModel::dismissErrorSheet,
            onDismissAcquire = viewModel::dismissAcquire,
            onGetAsset = onGetAsset,
        )

        FeeDetails(
            isVisible = showSelectTxSpeed,
            screen = snapshot?.networkFee,
            onSelectFee = viewModel::changeFeeSelection,
            onSelectFeeAsset = viewModel::changeFeeAsset,
            onCancel = { showSelectTxSpeed = false },
        )

        ModalBottomSheet(
            item = payload?.takeIf { showSimulationDetails },
            onDismissRequest = { showSimulationDetails = false },
            expansion = SheetExpansion.Full,
            title = { stringResource(R.string.common_details) },
        ) { payload ->
            LazyColumn {
                simulationPayloadDetailsContent(
                    primaryFields = payload.primary,
                    secondaryFields = payload.secondary,
                    onAddressClick = openPayloadAddress,
                )
            }
        }

        ConfirmDetailsSheet(
            item = details?.takeIf { showDetails },
            onDismiss = { showDetails = false },
        )

        ModalBottomSheet(
            isVisible = isVerificationVisible,
            onDismissRequest = viewModel::dismissVerification,
            expansion = SheetExpansion.Full,
            title = stringResource(R.string.info_payment_verification_title),
            actions = {
                IconButton(onClick = { isVerificationInfoVisible = true }) {
                    Icon(AppIcons.InfoOutlined, contentDescription = stringResource(R.string.common_learn_more))
                }
            },
        ) {
            viewState?.verification?.let {
                WebView(
                    url = it.url,
                    bridge = viewModel.verificationBridge,
                    modifier = Modifier.fillMaxSize(),
                )
            }
        }

        InfoBottomSheet(
            item = GemInfoTopic.PaymentVerification.infoSheet().takeIf { isVerificationInfoVisible },
            onClose = { isVerificationInfoVisible = false },
        )
    }

    if (isVerificationFailed) {
        ErrorDialog(
            message = stringResource(R.string.errors_error_occurred),
            onDismiss = viewModel::dismissVerificationError,
        )
    }

    ErrorDialog(
        message = executeErrorText,
        onDismiss = viewModel::dismissExecuteError,
        title = stringResource(R.string.errors_transfer_error),
    )
}

@Composable
private fun ConfirmLinkItem(model: ListItemModel, listPosition: ListPosition, link: GemConfirmRowLink, onClick: () -> Unit) {
    ListItem(
        model = model,
        listPosition = listPosition,
        modifier = when (link) {
            GemConfirmRowLink.ENABLED -> Modifier.clickable(onClick = onClick)
            GemConfirmRowLink.NONE, GemConfirmRowLink.DISABLED -> Modifier
        },
        accessory = when (link) {
            GemConfirmRowLink.NONE -> null

            GemConfirmRowLink.ENABLED, GemConfirmRowLink.DISABLED -> {
                { DataBadgeChevron() }
            }
        },
    )
}

@Composable
private fun ConfirmDetailsRow(item: GemConfirmDetails, listPosition: ListPosition, onClick: () -> Unit) {
    when (item) {
        is GemConfirmDetails.Swap -> SwapDetailsSummaryItem(
            details = item.details,
            onClick = onClick,
            listPosition = listPosition,
        )

        is GemConfirmDetails.Perpetual -> PerpetualDetailsSummaryItem(
            details = item.details,
            onClick = onClick,
            listPosition = listPosition,
        )
    }
}

@Composable
private fun ConfirmDetailsSheet(item: GemConfirmDetails?, onDismiss: () -> Unit) {
    val swap = when (item) {
        is GemConfirmDetails.Swap -> item.details
        is GemConfirmDetails.Perpetual, null -> null
    }
    val perpetual = when (item) {
        is GemConfirmDetails.Perpetual -> item.details
        is GemConfirmDetails.Swap, null -> null
    }
    SwapDetailsBottomSheet(isVisible = swap != null, details = swap, onDismiss = onDismiss)
    PerpetualDetailsBottomSheet(isVisible = perpetual != null, details = perpetual, onDismiss = onDismiss)
}

private val loadingButton = GemConfirmButton(GemConfirmButtonKind.CONFIRM, GemButtonState.LOADING, GemKeystoreAuthentication.NONE)
