package com.gemwallet.android.features.explore.presents

import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.features.explore.viewmodels.ExploreViewModel

@Composable
fun ExploreScreen(onAction: (ExploreAction.Navigation) -> Unit, listState: LazyListState = rememberLazyListState(), viewModel: ExploreViewModel = hiltViewModel()) {
    val explore by viewModel.explore.collectAsStateWithLifecycle()
    val isRefreshing by viewModel.isRefreshing.collectAsStateWithLifecycle()

    ExploreScene(
        explore = explore,
        isRefreshing = isRefreshing,
        listState = listState,
        onAction = { action ->
            when (action) {
                ExploreAction.Refresh -> viewModel.refresh()
                is ExploreAction.Navigation -> onAction(action)
            }
        },
    )
}
