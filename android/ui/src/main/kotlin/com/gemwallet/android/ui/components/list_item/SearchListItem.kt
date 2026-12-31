package com.gemwallet.android.ui.components.list_item

import androidx.compose.foundation.clickable
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.models.ListPosition
import uniffi.gemstone.GemSearchListRow

@Composable
fun SearchListItem(row: GemSearchListRow, listPosition: ListPosition, onClick: () -> Unit) {
    ListItem(
        model = ListItemModel(title = row.list.name, subtitle = row.subtitle, image = ListItemImage.Url(row.imageUrl, placeholder = row.list.name)),
        listPosition = listPosition,
        modifier = Modifier.clickable(onClick = onClick).testTag(row.list.id),
        minHeight = ListItemDefaults.plainMinHeight,
        accessory = { DataBadgeChevron() },
    )
}
