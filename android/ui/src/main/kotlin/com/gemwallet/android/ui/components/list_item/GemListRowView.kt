package com.gemwallet.android.ui.components.list_item

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import com.gemwallet.android.ui.components.InfoBottomSheet
import com.gemwallet.android.ui.components.clickable
import com.gemwallet.android.ui.components.clipboard.rememberClipboard
import com.gemwallet.android.ui.components.image.IconWithBadge
import com.gemwallet.android.ui.components.image.ListItemImageView
import com.gemwallet.android.ui.components.list_head.HeaderIcon
import com.gemwallet.android.ui.components.list_item.property.AssetRatePropertyItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.property.PropertyNetworkItem
import com.gemwallet.android.ui.components.progress.CircularProgressIndicator16
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.localization.textRes
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.open
import com.gemwallet.android.ui.style.color
import com.gemwallet.android.ui.style.icon
import com.gemwallet.android.ui.theme.headerIconSize
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingLarge
import com.gemwallet.android.ui.theme.paddingSmall
import uniffi.gemstone.GemListRow
import uniffi.gemstone.GemListSectionFooter
import uniffi.gemstone.GemRowAction

fun LazyListScope.gemListSectionFooter(footer: GemListSectionFooter, key: Any) {
    val text = footer.textRes() ?: return
    item(key = key) {
        Text(
            modifier = Modifier.padding(horizontal = paddingLarge),
            text = stringResource(text),
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.secondary,
        )
    }
}

@Composable
fun GemListRowView(
    row: GemListRow,
    listPosition: ListPosition,
    modifier: Modifier = Modifier,
    onToggle: ((GemRowAction, Boolean) -> Unit)? = null,
    onSelect: ((GemRowAction) -> Unit)? = null,
    onSelectAddress: ((String) -> Unit)? = null,
    action: GemRowAction? = null,
    accessory: (@Composable () -> Unit)? = null,
) {
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    val clipboard = rememberClipboard()
    val selectAction = onSelect?.let { action ?: row.action() }
    val rowModifier = row.action()?.let { modifier.testTag(it.identifier()) } ?: modifier

    when (val row = row.uiModel(context)) {
        is GemListRowUIModel.Notice -> {
            var showInfo by rememberSaveable { mutableStateOf(false) }
            WarningItem(
                title = row.title,
                message = row.message,
                color = row.kind.color(),
                position = listPosition,
                icon = row.kind.icon(),
                onClick = row.info?.let { { showInfo = true } },
            )
            InfoBottomSheet(item = row.info.takeIf { showInfo }) { showInfo = false }
        }

        is GemListRowUIModel.Provider -> {
            val openContract = row.contract?.let { contract -> onSelectAddress?.let { select -> { select(contract) } } }
            ListItem(
                model = row.model,
                listPosition = listPosition,
                modifier = rowModifier.then(openContract?.let { Modifier.clickable(onClick = it) } ?: Modifier),
                minHeight = ListItemDefaults.plainMinHeight,
                accessory = if (openContract == null) accessory else ({ DataBadgeChevron() }),
            )
        }

        is GemListRowUIModel.Item -> {
            val selects = selectAction != null && row.url == null
            val openAddress = row.address?.let { address -> onSelectAddress?.let { select -> { select(address) } } }
            val onClick = when {
                openAddress != null -> openAddress
                row.url != null -> ({ uriHandler.open(context, row.url) })
                selects -> ({ onSelect(selectAction) })
                else -> null
            }
            GemListRowMenu(items = row.menu, onClick = onClick) { menuModifier ->
                ListItem(
                    model = row.model,
                    listPosition = listPosition,
                    modifier = rowModifier.then(menuModifier),
                    minHeight = ListItemDefaults.plainMinHeight,
                    accessory = when {
                        row.trailingImage != null -> {
                            { DataBadgeChevron(isShowChevron = selects) { ListItemImageView(image = row.trailingImage, size = row.trailingImageSize) } }
                        }

                        openAddress != null || row.url != null || row.opensAnotherScreen || selects -> {
                            {
                                DataBadgeChevron()
                                if (accessory != null) accessory()
                            }
                        }

                        else -> accessory
                    },
                )
            }
        }

        is GemListRowUIModel.Rate -> AssetRatePropertyItem(title = row.title, rate = row.rate, listPosition = listPosition)

        is GemListRowUIModel.Icon -> Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = paddingDefault, bottom = paddingSmall),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            row.imageUrl?.let { url -> IconWithBadge(image = ListItemImage.Url(url, row.icon.placeholder), size = headerIconSize) } ?: HeaderIcon(row.icon)
        }

        is GemListRowUIModel.Avatar -> Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = paddingDefault, bottom = paddingSmall),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            ListItemImageView(image = row.image, size = headerIconSize)
        }

        is GemListRowUIModel.Address -> GemListRowMenu(items = row.menu, onClick = { clipboard.copy(row.copy) }) { menuModifier ->
            AddressRow(address = row.address, listPosition = listPosition, modifier = menuModifier)
        }

        is GemListRowUIModel.Network -> PropertyNetworkItem(
            chain = row.chain,
            value = row.name,
            listPosition = listPosition,
            onOpenNetwork = selectAction?.let { selected -> { onSelect(selected) } },
        )

        is GemListRowUIModel.Toggle -> ListItem(
            model = row.model,
            listPosition = listPosition,
            modifier = rowModifier,
            minHeight = ListItemDefaults.plainMinHeight,
            accessory = { Switch(checked = row.isOn, onCheckedChange = { onToggle?.invoke(row.action, it) }, modifier = Modifier.semantics { contentDescription = row.model.title }) },
        )

        is GemListRowUIModel.Picker -> ListItem(
            model = row.model,
            listPosition = listPosition,
            modifier = rowModifier.clickable { onSelect?.invoke(row.action) },
            minHeight = ListItemDefaults.plainMinHeight,
            accessory = {
                DataBadgeChevron()
                accessory?.invoke()
            },
        )

        is GemListRowUIModel.Social -> Column {
            row.links.forEachIndexed { index, link ->
                ListItem(
                    model = link.uiModel(context).model,
                    listPosition = ListPosition.getPosition(index, row.links.size),
                    modifier = Modifier.clickable { uriHandler.open(context, link.url) },
                    minHeight = ListItemDefaults.plainMinHeight,
                    accessory = { DataBadgeChevron() },
                )
            }
        }

        GemListRowUIModel.Loading -> Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(paddingDefault),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            CircularProgressIndicator16()
        }
    }
}

@Composable
private fun GemListRowMenu(items: List<GemListRowMenuItem>, onClick: (() -> Unit)?, content: @Composable (Modifier) -> Unit) {
    if (items.isEmpty()) {
        content(onClick?.let { Modifier.clickable(onClick = it) } ?: Modifier)
        return
    }
    val context = LocalContext.current
    val uriHandler = LocalUriHandler.current
    val clipboard = rememberClipboard()
    var isExpanded by remember { mutableStateOf(false) }

    DropDownContextItem(
        isExpanded = isExpanded,
        onDismiss = { isExpanded = false },
        onLongClick = { isExpanded = true },
        onClick = onClick ?: {},
        content = content,
        menuItems = {
            items.forEach { item ->
                DropdownMenuItem(
                    text = { Text(text = item.title) },
                    trailingIcon = {
                        when (item) {
                            is GemListRowMenuItem.Copy -> Icon(AppIcons.ContentCopy, contentDescription = null)
                            is GemListRowMenuItem.Open -> DataBadgeChevron()
                        }
                    },
                    onClick = {
                        isExpanded = false
                        when (item) {
                            is GemListRowMenuItem.Copy -> clipboard.copy(item.value)
                            is GemListRowMenuItem.Open -> uriHandler.open(context, item.url)
                        }
                    },
                )
            }
        },
    )
}
