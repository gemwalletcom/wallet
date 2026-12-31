package com.gemwallet.android.features.explore.presents

import com.gemwallet.android.domains.search.WalletSearchTag
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.AssetList
import uniffi.gemstone.MarketMetric

sealed interface ExploreAction {
    sealed interface Navigation : ExploreAction

    data class OpenList(val scope: WalletSearchTag, val title: String) : Navigation
    data class OpenLists(val lists: List<AssetList>) : Navigation
    data class OpenAsset(val assetId: AssetId) : Navigation

    data class OpenChart(val metric: MarketMetric) : ExploreAction
    data object Refresh : ExploreAction
}
