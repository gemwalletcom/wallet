package com.gemwallet.android.ui.components.list_item.transaction

import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.tooling.preview.Preview
import androidx.compose.ui.unit.dp
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.model.text
import com.gemwallet.android.ui.components.image.AssetIcon
import com.gemwallet.android.ui.components.image.BadgeCircle
import com.gemwallet.android.ui.components.image.IconWithBadge
import com.gemwallet.android.ui.components.list_item.ListItem
import com.gemwallet.android.ui.components.list_item.ListItemDefaults
import com.gemwallet.android.ui.components.list_item.ListItemImage
import com.gemwallet.android.ui.components.list_item.ListItemSupportText
import com.gemwallet.android.ui.components.list_item.ListItemTitleText
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.progress.CircularProgressIndicator10
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.localization.statusLabelRes
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.style.color
import com.gemwallet.android.ui.theme.Spacer8
import com.gemwallet.android.ui.theme.alpha10
import com.gemwallet.android.ui.theme.listItemIconSize
import com.gemwallet.android.ui.theme.paddingHalfSmall
import com.gemwallet.android.ui.theme.space0
import com.gemwallet.android.ui.theme.space2
import com.gemwallet.android.ui.theme.space6
import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import uniffi.gemstone.GemFormattedNumber
import uniffi.gemstone.GemNumberDisplay
import uniffi.gemstone.GemNumberNotation
import uniffi.gemstone.GemNumberRounding
import uniffi.gemstone.GemNumberUnit
import uniffi.gemstone.GemPrecision
import uniffi.gemstone.GemTransactionBadge
import uniffi.gemstone.GemTransactionRow
import uniffi.gemstone.GemTransactionRowSubtitle
import uniffi.gemstone.GemTransactionRowValue
import uniffi.gemstone.GemTransactionStateTone
import uniffi.gemstone.GemTransactionStatus
import uniffi.gemstone.GemTransactionTitle
import uniffi.gemstone.GemValueTone
import uniffi.gemstone.assetText

private val badgeStartPadding = 5.dp

@Composable
fun TransactionItem(data: GemTransactionRow, listPosition: ListPosition, onClick: (() -> Unit)?) {
    val context = LocalContext.current
    ListItem(
        modifier = Modifier
            .clickable(enabled = onClick != null) { onClick?.invoke() }
            .testTag("transaction"),
        minHeight = ListItemDefaults.iconMinHeight,
        titleSubtitleSpacing = space0,
        leading = { TransactionIcon(data) },
        title = {
            ListItemTitleText(
                text = data.title.string(context),
                titleBadge = { TransactionStatusBadge(data) },
            )
        },
        subtitle = data.subtitle.text(context)?.let { { ListItemSupportText(it) } },
        listPosition = listPosition,
        trailing = {
            Column(horizontalAlignment = Alignment.End) {
                ListItemTitleText(
                    text = data.value.text().orEmpty(),
                    color = data.valueTone.color(),
                )
                data.equivalentValue.text()?.let {
                    ListItemSupportText(it)
                }
            }
            if (onClick != null) {
                DataBadgeChevron()
            }
        },
    )
}

@Composable
private fun TransactionIcon(data: GemTransactionRow) = when (data.badge) {
    GemTransactionBadge.INCOMING,
    GemTransactionBadge.OUTGOING,
    -> DirectionBadgedIcon(data)

    GemTransactionBadge.ASSET -> AssetIcon(data.icon)
}

private const val BADGE_ICON_SCALE = 0.65f

@Composable
private fun DirectionBadgedIcon(data: GemTransactionRow) {
    val size = listItemIconSize
    val icon = when (data.badge) {
        GemTransactionBadge.INCOMING -> AppIcons.ArrowDownward
        GemTransactionBadge.OUTGOING, GemTransactionBadge.ASSET -> AppIcons.ArrowUpward
    }
    val color = when (data.badge) {
        GemTransactionBadge.INCOMING -> MaterialTheme.colorScheme.tertiary
        GemTransactionBadge.OUTGOING, GemTransactionBadge.ASSET -> MaterialTheme.colorScheme.primary
    }
    IconWithBadge(
        image = ListItemImage.Asset(data.icon),
        size = size,
    ) {
        BadgeCircle(size = size, color = color) {
            Icon(
                imageVector = icon,
                contentDescription = null,
                tint = Color.White,
                modifier = Modifier.fillMaxSize(BADGE_ICON_SCALE),
            )
        }
    }
}

@Composable
private fun TransactionStatusBadge(row: GemTransactionRow) {
    if (!row.status.showsBadge) return
    val text = stringResource(row.state.toPrimitives().statusLabelRes())
    val color = row.status.tone.color()
    Row(
        Modifier
            .padding(start = badgeStartPadding)
            .background(
                color = color.copy(alpha = alpha10),
                shape = RoundedCornerShape(space6),
            ),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(
            modifier = Modifier.padding(
                start = badgeStartPadding,
                top = space2,
                end = paddingHalfSmall,
                bottom = space2,
            ),
            text = text,
            color = color,
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
            style = MaterialTheme.typography.labelMedium,
        )
        if (row.status.showsProgress) {
            CircularProgressIndicator10(color = color)
            Spacer8()
        }
    }
}

@Composable
@Preview
fun PreviewTransactionItem() {
    val asset = Asset(id = AssetId(Chain.Bitcoin), name = "Bitcoin", symbol = "BTC", decimals = 8u, type = AssetType.NATIVE)
    MaterialTheme {
        TransactionItem(
            data = previewRow(
                asset = asset,
                title = GemTransactionTitle.Transfer,
                status = GemTransactionStatus(tone = GemTransactionStateTone.PENDING, showsBadge = true, showsProgress = true),
                subtitle = GemTransactionRowSubtitle.ToAddress("btc12312sdfksdjfks"),
                value = previewAmount(-0.9998888999, "BTC"),
                equivalentValue = null,
                valueTone = GemValueTone.PLAIN,
                badge = GemTransactionBadge.OUTGOING,
            ),
            listPosition = ListPosition.Single,
            onClick = {},
        )
    }
}

@Composable
@Preview
fun PreviewSwapTransactionItem() {
    val asset = Asset(id = AssetId(Chain.SmartChain), name = "SmartChain", symbol = "BNB", decimals = 18u, type = AssetType.NATIVE)
    MaterialTheme {
        TransactionItem(
            data = previewRow(
                asset = asset,
                title = GemTransactionTitle.Swap,
                status = GemTransactionStatus(tone = GemTransactionStateTone.SUCCESS, showsBadge = false, showsProgress = false),
                subtitle = GemTransactionRowSubtitle.None,
                value = previewAmount(19.0, "TON"),
                equivalentValue = previewAmount(-0.09, "BNB"),
                valueTone = GemValueTone.POSITIVE,
                badge = GemTransactionBadge.ASSET,
            ),
            listPosition = ListPosition.Single,
            onClick = {},
        )
    }
}

private fun previewAmount(value: Double, symbol: String) = GemFormattedNumber(
    value = value,
    unit = GemNumberUnit.Symbol(symbol = symbol),
    display = GemNumberDisplay.Number(precision = GemPrecision.Fraction(min = 0, max = 32)),
    notation = GemNumberNotation.PLAIN,
    tone = GemValueTone.PLAIN,
    rounding = GemNumberRounding.TOWARD_ZERO,
    exact = null,
)

private fun previewRow(
    asset: Asset,
    title: GemTransactionTitle,
    status: GemTransactionStatus,
    subtitle: GemTransactionRowSubtitle,
    value: GemFormattedNumber,
    equivalentValue: GemFormattedNumber?,
    valueTone: GemValueTone,
    badge: GemTransactionBadge,
) = GemTransactionRow(
    id = "${asset.id.chain.string}_preview",
    asset = asset.toGem(),
    transactionType = uniffi.gemstone.TransactionType.TRANSFER,
    direction = uniffi.gemstone.TransactionDirection.OUTGOING,
    state = uniffi.gemstone.TransactionState.PENDING,
    createdAt = System.currentTimeMillis(),
    status = status,
    title = title,
    subtitle = subtitle,
    value = GemTransactionRowValue.Number(value),
    valueTone = valueTone,
    equivalentValue = equivalentValue?.let { GemTransactionRowValue.Number(it) } ?: GemTransactionRowValue.None,
    badge = badge,
    icon = assetText(asset.toGem()).icon,
)
