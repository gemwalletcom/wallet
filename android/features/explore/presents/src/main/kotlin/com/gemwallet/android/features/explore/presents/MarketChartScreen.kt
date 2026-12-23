package com.gemwallet.android.features.explore.presents

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.features.explore.viewmodels.MarketChartViewModel
import com.gemwallet.android.ui.components.RefreshOnTimer
import com.gemwallet.android.ui.components.chart.ChartSection
import com.gemwallet.android.ui.components.screen.PullToRefreshBox
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.localization.titleRes

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun MarketChartScreen(onCancel: () -> Unit, viewModel: MarketChartViewModel = hiltViewModel()) {
    val refreshIntervalMillis by viewModel.refreshIntervalMillis.collectAsStateWithLifecycle()
    RefreshOnTimer(refreshIntervalMillis, viewModel::refresh)

    val chartState by viewModel.chartUIState.collectAsStateWithLifecycle()
    val isRefreshing by viewModel.isRefreshing.collectAsStateWithLifecycle()

    Scene(
        title = stringResource(viewModel.metric.titleRes()),
        onClose = onCancel,
    ) {
        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = viewModel::refresh,
            containerColor = PullToRefreshDefaults.indicatorContainerColor,
        ) {
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                item { ChartSection(chartState, viewModel::setPeriod, viewModel::onZoom, viewModel::onPan) }
            }
        }
    }
}
