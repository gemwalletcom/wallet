package com.gemwallet.android.features.explore.presents

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.features.explore.viewmodels.ExploreViewModel
import uniffi.gemstone.MarketMetric

@Composable
fun ExploreScreen(onAction: (ExploreAction.Navigation) -> Unit, listState: LazyListState = rememberLazyListState(), viewModel: ExploreViewModel = hiltViewModel()) {
    val explore by viewModel.explore.collectAsStateWithLifecycle()
    val isRefreshing by viewModel.isRefreshing.collectAsStateWithLifecycle()

    var presentedMetric by rememberSaveable { mutableStateOf<MarketMetric?>(null) }

    ExploreScene(
        explore = explore,
        isRefreshing = isRefreshing,
        listState = listState,
        onAction = { action ->
            when (action) {
                is ExploreAction.OpenChart -> presentedMetric = action.metric
                ExploreAction.Refresh -> viewModel.refresh()
                is ExploreAction.Navigation -> onAction(action)
            }
        },
    )

    MarketChartSheet(metric = presentedMetric, onDismiss = { presentedMetric = null })
}
