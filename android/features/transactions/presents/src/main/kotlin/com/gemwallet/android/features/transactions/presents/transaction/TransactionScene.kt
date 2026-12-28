package com.gemwallet.android.features.transactions.presents.transaction

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.domains.asset.chain
import com.gemwallet.android.ext.toChain
import com.gemwallet.android.features.transactions.presents.transaction.components.TransactionSwapProgressItem
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.list_head.TransactionListHead
import com.gemwallet.android.ui.components.list_item.GemListRowView
import com.gemwallet.android.ui.components.list_item.property.AddressPropertyItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.models.navigation.ContactAddressDraft
import com.gemwallet.android.ui.theme.padding16
import com.gemwallet.android.ui.theme.paddingSmall
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.ChainAddress
import com.wallet.core.primitives.NFTAssetId
import uniffi.gemstone.GemGroup
import uniffi.gemstone.GemListItem
import uniffi.gemstone.GemTransactionDetailRow
import uniffi.gemstone.GemTransactionHeaderAction

@Composable
internal fun TransactionScene(title: String, sections: List<GemGroup>, headerAction: GemTransactionHeaderAction?, chain: Chain, onAction: (TransactionAction) -> Unit) {
    val context = LocalContext.current
    Scene(
        title = title,
        actions = {
            IconButton(onClick = { onAction(TransactionAction.Share) }) {
                Icon(AppIcons.Share, stringResource(R.string.common_share))
            }
        },
        onClose = { onAction(TransactionAction.Close) },
    ) {
        LazyColumn(modifier = Modifier.fillMaxSize().testTag("transaction_details")) {
            sections.forEach { group ->
                itemsPositioned(group.items.filterIsInstance<GemListItem.TransactionDetail>().map { it.item }, key = { _, item -> item.id }) { position, item ->
                    when (val row = item.row) {
                        is GemTransactionDetailRow.Participant -> AddressPropertyItem(
                            row = row.row,
                            listPosition = position,
                            onClick = { onAction(TransactionAction.OpenAddress(ChainAddress(row.row.chain.toChain(), row.row.address))) },
                            onCreateContact = { contact -> onAction(TransactionAction.CreateContact(ContactAddressDraft(row.row.chain.toChain(), contact.address, contact.memo))) },
                            onAddToContact = { contact -> onAction(TransactionAction.AddToContact(ContactAddressDraft(row.row.chain.toChain(), contact.address, contact.memo))) },
                        )

                        is GemTransactionDetailRow.Fee -> GemListRowView(
                            row = row.row,
                            listPosition = position,
                            modifier = Modifier.clickable { onAction(TransactionAction.ShowFeeDetails) },
                            accessory = { DataBadgeChevron() },
                        )

                        is GemTransactionDetailRow.SwapProgress -> TransactionSwapProgressItem(row.progress)

                        is GemTransactionDetailRow.Refund -> GemListRowView(
                            row = row.refund.row,
                            listPosition = position,
                            modifier = Modifier.clickable { onAction(TransactionAction.OpenAsset(AssetId(row.refund.assetId))) },
                            accessory = { DataBadgeChevron() },
                        )

                        is GemTransactionDetailRow.Row -> GemListRowView(
                            row = row.row,
                            listPosition = position,
                            onSelectAddress = { address -> onAction(TransactionAction.OpenAddress(ChainAddress(chain, address))) },
                        )

                        is GemTransactionDetailRow.Header -> TransactionListHead(
                            header = row.header,
                            onClick = headerAction?.let { action -> { onAction(action.navigation()) } },
                            onAssetClick = { onAction(TransactionAction.OpenAsset(it)) },
                        )

                        is GemTransactionDetailRow.SwapAgain -> MainActionButton(
                            title = row.title.string(context),
                            modifier = Modifier.padding(horizontal = padding16, vertical = paddingSmall),
                            onClick = {
                                onAction(
                                    TransactionAction.OpenSwap(
                                        fromAssetId = AssetId(row.swap.fromAssetId),
                                        toAssetId = AssetId(row.swap.toAssetId),
                                    ),
                                )
                            },
                        )
                    }
                }
            }
        }
    }
}

private fun GemTransactionHeaderAction.navigation(): TransactionAction.Navigation = when (this) {
    is GemTransactionHeaderAction.Asset -> TransactionAction.OpenAsset(AssetId(assetId))
    is GemTransactionHeaderAction.Nft -> TransactionAction.OpenNft(NFTAssetId(assetId))
    is GemTransactionHeaderAction.Swap -> TransactionAction.OpenSwap(fromAssetId = AssetId(fromAssetId), toAssetId = AssetId(toAssetId))
    is GemTransactionHeaderAction.Perpetual -> TransactionAction.OpenPerpetual(AssetId(assetId))
}
