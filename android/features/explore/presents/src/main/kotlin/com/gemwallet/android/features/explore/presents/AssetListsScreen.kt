package com.gemwallet.android.features.explore.presents

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.domains.search.WalletSearchTag
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.screen.Scene
import com.wallet.core.primitives.AssetList
import uniffi.gemstone.searchListRows

@Composable
fun AssetListsScreen(lists: List<AssetList>, onOpenList: (WalletSearchTag, String) -> Unit, onCancel: () -> Unit) {
    val rows = remember(lists) { searchListRows(lists.map { it.toGem() }) }
    Scene(title = stringResource(R.string.common_lists), onClose = onCancel) {
        LazyColumn(modifier = Modifier.fillMaxSize()) {
            searchListItems(rows = rows, onOpenList = onOpenList)
        }
    }
}
