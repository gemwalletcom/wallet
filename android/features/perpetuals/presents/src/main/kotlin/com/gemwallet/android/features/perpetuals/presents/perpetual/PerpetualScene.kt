package com.gemwallet.android.features.perpetuals.presents.perpetual

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.features.perpetuals.presents.components.PerpetualActions
import com.gemwallet.android.features.perpetuals.presents.components.PerpetualModifyBottomSheet
import com.gemwallet.android.features.perpetuals.presents.components.positionProperties
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.LoadOnListEnd
import com.gemwallet.android.ui.components.chart.CandleChartSection
import com.gemwallet.android.ui.components.clickable
import com.gemwallet.android.ui.components.list_item.AssetListItem
import com.gemwallet.android.ui.components.list_item.DaySectionedList
import com.gemwallet.android.ui.components.list_item.GemListRowView
import com.gemwallet.android.ui.components.list_item.SubheaderItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.list_item.rememberDateSections
import com.gemwallet.android.ui.components.list_item.transaction.transactionsList
import com.gemwallet.android.ui.components.screen.PullToRefreshBox
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.localization.stringRes
import com.gemwallet.android.ui.models.StateViewType
import com.gemwallet.android.ui.theme.WalletTheme
import com.wallet.core.primitives.ChartPeriod
import com.wallet.core.primitives.PerpetualDirection
import com.wallet.core.primitives.TransactionId
import uniffi.gemstone.GemCandleChart
import uniffi.gemstone.GemInfoTopic
import uniffi.gemstone.GemListRow
import uniffi.gemstone.GemListRowTitle
import uniffi.gemstone.GemLocalizedText
import uniffi.gemstone.GemPerpetualButton
import uniffi.gemstone.GemPerpetualButtonRow
import uniffi.gemstone.GemPerpetualDetails
import uniffi.gemstone.GemPerpetualPositionDetail
import uniffi.gemstone.GemPerpetualPositionDetailRow
import uniffi.gemstone.GemPerpetualSection
import uniffi.gemstone.GemTransactionRow
import uniffi.gemstone.GemValueTone

@Composable
internal fun PerpetualScene(
    details: GemPerpetualDetails?,
    transactions: DaySectionedList<GemTransactionRow>,
    chart: StateViewType<GemCandleChart>,
    period: ChartPeriod,
    periods: List<ChartPeriod>,
    isRefreshing: Boolean,
    showModifyDialog: Boolean = false,
    onDismissModify: () -> Unit,
    snackbar: SnackbarHostState? = null,
    onAction: (PerpetualAction) -> Unit,
) {
    val onButton: (GemPerpetualButton) -> Unit = { action ->
        when (action) {
            GemPerpetualButton.LONG -> onAction(PerpetualAction.OpenPosition(PerpetualDirection.Long))
            GemPerpetualButton.SHORT -> onAction(PerpetualAction.OpenPosition(PerpetualDirection.Short))
            GemPerpetualButton.MODIFY -> onAction(PerpetualAction.ModifyPosition)
            GemPerpetualButton.CLOSE -> onAction(PerpetualAction.ClosePosition)
            GemPerpetualButton.INCREASE -> onAction(PerpetualAction.IncreasePosition)
            GemPerpetualButton.REDUCE -> onAction(PerpetualAction.ReducePosition)
            GemPerpetualButton.LEVERAGE -> onAction(PerpetualAction.ChangeLeverage)
        }
    }

    Scene(
        title = details?.title ?: stringResource(R.string.perpetuals_title),
        onClose = { onAction(PerpetualAction.Close) },
        snackbar = snackbar,
    ) {
        val transactionSections = rememberDateSections(transactions)
        val onAutocloseClick: () -> Unit = { onAction(PerpetualAction.Autoclose) }
        val onTransactionClick: (TransactionId) -> Unit = { onAction(PerpetualAction.OpenTransaction(it)) }
        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = { onAction(PerpetualAction.Refresh) },
        ) {
            val listState = rememberLazyListState()
            LoadOnListEnd(listState) { onAction(PerpetualAction.TransactionsEndReached) }
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
                state = listState,
            ) {
                item {
                    CandleChartSection(
                        state = chart,
                        period = period,
                        periods = periods,
                        onPeriodSelect = { onAction(PerpetualAction.SelectChartPeriod(it)) },
                        onZoom = { magnification, anchor -> onAction(PerpetualAction.ZoomChart(magnification, anchor)) },
                        onPan = { onAction(PerpetualAction.PanChart(it)) },
                    )
                }
                val allowsActions = details?.allowsActions == true
                details?.sections.orEmpty().forEach { section ->
                    when (section) {
                        is GemPerpetualSection.Position -> {
                            item { SubheaderItem(section.stringRes()) }
                            positionProperties(
                                position = details?.positionRow?.row,
                                rows = section.rows,
                                enabled = allowsActions,
                                onAutocloseClick = onAutocloseClick,
                            )
                        }

                        is GemPerpetualSection.Info -> {
                            if (section.buttons.isNotEmpty()) {
                                item { PerpetualActions(section.buttons, allowsActions) { onButton(it) } }
                            }
                            item { SubheaderItem(section.stringRes()) }
                            itemsPositioned(section.rows) { rowPosition, row -> GemListRowView(row = row, listPosition = rowPosition) }
                        }
                    }
                }
                itemsPositioned(details?.associatedAssets.orEmpty()) { position, associatedAsset ->
                    AssetListItem(
                        row = associatedAsset.row,
                        listPosition = position,
                        modifier = Modifier.clickable { onAction(PerpetualAction.OpenAsset(associatedAsset.asset.toPrimitives().id)) },
                        accessory = { DataBadgeChevron() },
                    )
                }
                if (transactions.items.isNotEmpty()) {
                    transactionsList(transactionSections, onTransactionClick)
                }
            }
        }
    }

    PerpetualModifyBottomSheet(
        isVisible = showModifyDialog,
        title = stringResource(R.string.perpetual_modify),
        buttons = details?.modifyButtons.orEmpty(),
        onDismiss = onDismissModify,
        onSelect = { onButton(it) },
    )
}

@Preview
@Composable
private fun PerpetualScenePreview() {
    WalletTheme {
        PerpetualScene(
            details = GemPerpetualDetails(
                title = "Bitcoin Perpetual",
                allowsActions = true,
                sections = listOf(
                    GemPerpetualSection.Position(
                        rows = listOf(
                            GemPerpetualPositionDetail(GemPerpetualPositionDetailRow.PNL, GemListRow.Text(GemListRowTitle.PNL, "+$460.25 (+9.64%)")),
                            GemPerpetualPositionDetail(
                                GemPerpetualPositionDetailRow.AUTOCLOSE,
                                GemListRow.Lines(
                                    title = GemListRowTitle.AUTO_CLOSE,
                                    lines = listOf(GemLocalizedText.Text("TP $95,000.00"), GemLocalizedText.Text("SL $90,050.00")),
                                    info = GemInfoTopic.AutoClose,
                                ),
                            ),
                        ),
                    ),
                    GemPerpetualSection.Info(
                        buttons = listOf(
                            GemPerpetualButtonRow(GemPerpetualButton.MODIFY, GemValueTone.NEUTRAL),
                            GemPerpetualButtonRow(GemPerpetualButton.CLOSE, GemValueTone.NEGATIVE),
                        ),
                        rows = listOf(GemListRow.Text(GemListRowTitle.DAILY_VOLUME, "$15.00B")),
                    ),
                ),
                modifyButtons = listOf(
                    GemPerpetualButtonRow(GemPerpetualButton.INCREASE, GemValueTone.NEUTRAL),
                    GemPerpetualButtonRow(GemPerpetualButton.REDUCE, GemValueTone.NEGATIVE),
                ),
                position = null,
                positionRow = null,
                associatedAssets = emptyList(),
            ),
            transactions = DaySectionedList(emptyList(), emptyList()),
            chart = StateViewType.Loading,
            period = ChartPeriod.Day,
            periods = ChartPeriod.entries,
            isRefreshing = false,
            onDismissModify = {},
            onAction = {},
        )
    }
}
