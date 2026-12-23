package com.gemwallet.android.features.explore.viewmodels

import androidx.lifecycle.SavedStateHandle
import com.gemwallet.android.ui.models.navigation.RouteArgument
import com.wallet.core.primitives.MarketMetric

internal fun SavedStateHandle.marketMetric(): MarketMetric = get<MarketMetric>(RouteArgument.Type.key) ?: MarketMetric.MarketCap
