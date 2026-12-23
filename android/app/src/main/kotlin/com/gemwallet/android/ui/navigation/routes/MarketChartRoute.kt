package com.gemwallet.android.ui.navigation.routes

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import com.gemwallet.android.features.explore.presents.MarketChartScreen
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.gemwallet.android.ui.navigation.routeArguments
import com.wallet.core.primitives.MarketMetric
import kotlinx.serialization.Serializable

@Serializable
data class MarketChartRoute(val metric: MarketMetric) : NavKey

fun EntryProviderScope<NavKey>.marketChartScreen(onCancel: () -> Unit) {
    entry<MarketChartRoute>(
        metadata = { key -> routeArguments(RouteArgument.Type to key.metric) },
    ) {
        MarketChartScreen(onCancel = onCancel)
    }
}
