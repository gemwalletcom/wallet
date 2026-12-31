package com.gemwallet.android.ui.navigation.routes

import androidx.navigation3.runtime.EntryProviderScope
import androidx.navigation3.runtime.NavKey
import com.gemwallet.android.domains.search.WalletSearchTag
import com.gemwallet.android.features.explore.presents.AssetListsScreen
import com.wallet.core.primitives.AssetList
import kotlinx.serialization.Serializable

const val ExploreRoute = "explore"

@Serializable
data class AssetListsRoute(val lists: List<AssetList>) : NavKey

fun EntryProviderScope<NavKey>.assetListsScreen(onOpenList: (WalletSearchTag, String) -> Unit, onCancel: () -> Unit) {
    entry<AssetListsRoute> { key ->
        AssetListsScreen(lists = key.lists, onOpenList = onOpenList, onCancel = onCancel)
    }
}
