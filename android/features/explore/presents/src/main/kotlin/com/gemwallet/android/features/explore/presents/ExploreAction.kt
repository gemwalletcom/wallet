package com.gemwallet.android.features.explore.presents

import com.gemwallet.android.domains.search.WalletSearchTag
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.MarketMetric

sealed interface ExploreAction {
    sealed interface Navigation : ExploreAction

    data object Search : Navigation
    data class OpenList(val scope: WalletSearchTag, val title: String) : Navigation
    data class OpenChart(val metric: MarketMetric) : Navigation
    data class OpenAsset(val assetId: AssetId) : Navigation

    data object Refresh : ExploreAction
}
