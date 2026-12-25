package com.gemwallet.android.features.assets.presents.select

import com.wallet.core.primitives.Asset
import uniffi.gemstone.GemAssetsFilterSession

sealed interface SelectAssetAction {
    data object Cancel : SelectAssetAction
    data object AddAsset : SelectAssetAction
    data object OpenRecentsSheet : SelectAssetAction
    data object ShowAllAssets : SelectAssetAction
    data class Select(val asset: Asset) : SelectAssetAction
    data class SelectRecent(val asset: Asset) : SelectAssetAction
    data class Filter(val filter: GemAssetsFilterSession) : SelectAssetAction
}
