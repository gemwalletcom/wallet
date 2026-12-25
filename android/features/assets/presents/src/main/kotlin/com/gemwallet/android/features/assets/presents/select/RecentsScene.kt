package com.gemwallet.android.features.assets.presents.select

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.SearchBar
import com.gemwallet.android.ui.components.dialog.DialogBarClear
import com.gemwallet.android.ui.components.empty.EmptyContentView
import com.gemwallet.android.ui.components.list_item.AssetListItem
import com.gemwallet.android.ui.components.list_item.dateSectionedList
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.rememberDaySections
import com.gemwallet.android.ui.components.screen.ModalBottomSheet
import com.gemwallet.android.ui.components.screen.SheetExpansion
import com.gemwallet.android.ui.theme.SheetSizing
import uniffi.gemstone.GemEmptyStateKind
import uniffi.gemstone.GemRecentsViewState

@Composable
internal fun RecentsScene(isVisible: Boolean, viewState: GemRecentsViewState, query: TextFieldState, onAction: (RecentsAction) -> Unit) {
    ModalBottomSheet(
        isVisible = isVisible,
        onDismissRequest = { onAction(RecentsAction.Dismiss) },
        expansion = SheetExpansion.Full,
        title = stringResource(R.string.recent_activity_title),
        actions = {
            if (viewState.sections.showsClear) {
                DialogBarClear { onAction(RecentsAction.Clear) }
            }
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(SheetSizing.heightFraction),
        ) {
            SearchBar(query = query)
            val sections = rememberDaySections(viewState.days, day = { it.day }, label = { it.label }, items = { day -> day.recents.map { it.toPrimitives() } })
            val empty = viewState.sections.empty
            if (empty != null) {
                RecentsEmptyStateView(empty)
            } else {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    dateSectionedList(
                        sections = sections,
                        key = { _, recent -> "${recent.createdAt}-${recent.asset.id.toIdentifier()}" },
                    ) { position, recent ->
                        AssetListItem(
                            asset = recent.asset,
                            listPosition = position,
                            modifier = Modifier.clickable { onAction(RecentsAction.Select(recent.asset)) },
                            trailing = { DataBadgeChevron() },
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun RecentsEmptyStateView(kind: GemEmptyStateKind) {
    EmptyContentView(kind = kind, modifier = Modifier.fillMaxSize())
}
