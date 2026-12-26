package com.gemwallet.android.features.explore.presents

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.rememberViewModelStoreOwner
import com.gemwallet.android.features.explore.viewmodels.MarketChartViewModel
import com.gemwallet.android.ui.components.RefreshOnTimer
import com.gemwallet.android.ui.components.chart.ChartSection
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.gemwallet.android.ui.components.screen.SheetExpansion
import com.gemwallet.android.ui.localization.titleRes
import uniffi.gemstone.MarketMetric

@Composable
internal fun MarketChartSheet(metric: MarketMetric?, onDismiss: () -> Unit) {
    ModalBottomSheet(
        item = metric,
        onDismissRequest = onDismiss,
        expansion = SheetExpansion.Full,
        title = { stringResource(it.titleRes()) },
    ) { presented ->
        Column(modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
            MarketChart(presented)
        }
    }
}

@Composable
private fun MarketChart(metric: MarketMetric) {
    val viewModel = hiltViewModel<MarketChartViewModel, MarketChartViewModel.Factory>(
        viewModelStoreOwner = rememberViewModelStoreOwner(),
    ) { it.create(metric) }
    val refreshIntervalMillis by viewModel.refreshIntervalMillis.collectAsStateWithLifecycle()
    val chartState by viewModel.chartUIState.collectAsStateWithLifecycle()

    RefreshOnTimer(refreshIntervalMillis, viewModel::refresh)
    ChartSection(chartState, viewModel::setPeriod, viewModel::onZoom, viewModel::onPan)
}
