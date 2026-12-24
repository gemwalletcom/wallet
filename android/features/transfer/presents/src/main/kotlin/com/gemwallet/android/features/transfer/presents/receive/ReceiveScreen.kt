package com.gemwallet.android.features.transfer.presents.receive

import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.domains.asset.chain
import com.gemwallet.android.ext.toIdentifier
import com.gemwallet.android.features.transfer.presents.receive.components.rememberQRCodePainter
import com.gemwallet.android.features.transfer.viewmodels.receive.ReceiveViewModel
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.clickable
import com.gemwallet.android.ui.components.clipboard.rememberClipboard
import com.gemwallet.android.ui.components.list_head.CenteredListHead
import com.gemwallet.android.ui.components.list_head.HeaderIcon
import com.gemwallet.android.ui.components.list_item.ChainItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.parseMarkdownToAnnotatedString
import com.gemwallet.android.ui.components.screen.LoadingScene
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.models.ListPosition
import com.gemwallet.android.ui.shareText
import com.gemwallet.android.ui.theme.WindowDimension
import com.gemwallet.android.ui.theme.isCompactDimension
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingHalfSmall
import com.gemwallet.android.ui.theme.paddingSmall
import com.gemwallet.android.ui.theme.space0
import com.wallet.core.primitives.AssetData
import com.wallet.core.primitives.AssetId
import uniffi.gemstone.GemAssetText
import uniffi.gemstone.GemChainRow
import uniffi.gemstone.GemCopy
import uniffi.gemstone.chainRow

private val qrCardElevation = 3.dp

private val qrSize = 300.dp
private val qrSizeCompact = 220.dp
private val qrMinSize = 100.dp

@Composable
fun ReceiveScreen(assetId: AssetId, closeIcon: Boolean = false, onCancel: () -> Unit) {
    val viewModel = hiltViewModel<ReceiveViewModel, ReceiveViewModel.Factory>(
        key = assetId.toIdentifier(),
    ) { it.create(assetId) }
    val assetInfo by viewModel.asset.collectAsStateWithLifecycle()
    val networks by viewModel.networks.collectAsStateWithLifecycle()
    var isShowingNetworkSelector by rememberSaveable { mutableStateOf(false) }
    val info = assetInfo

    if (info != null) {
        LaunchedEffect(info.asset.id) {
            viewModel.setVisible()
        }
        val assetState = remember(info.asset.id) { viewModel.assetState(info.asset) }
        ReceiveScene(
            closeIcon = closeIcon,
            assetInfo = info,
            header = assetState.asset,
            warning = remember(assetState) { viewModel.warningText(assetState) },
            shareText = viewModel.shareAddress(),
            copyText = viewModel.copyAddress(),
            chainRow = networks.networks.firstOrNull { it.assetId == info.asset.id.toIdentifier() }?.row ?: chainRow(info.asset.id.chain.string),
            onSelectNetwork = if (networks.showsSelector) {
                { isShowingNetworkSelector = true }
            } else {
                null
            },
            onCancel = onCancel,
        )
        ReceiveNetworkSelector(
            isVisible = isShowingNetworkSelector,
            networks = networks.networks,
            selectedAssetId = info.asset.id,
            onConfirm = viewModel::selectAsset,
            onDismiss = { isShowingNetworkSelector = false },
        )
    } else {
        LoadingScene(title = stringResource(R.string.wallet_receive), onCancel)
    }
}

@Composable
private fun ReceiveScene(closeIcon: Boolean, assetInfo: AssetData, header: GemAssetText, warning: String, shareText: String?, copyText: GemCopy?, chainRow: GemChainRow, onSelectNetwork: (() -> Unit)?, onCancel: () -> Unit) {
    val context = LocalContext.current
    val clipboard = rememberClipboard()
    val shareTitle = stringResource(R.string.common_share)
    val isCompactHeight = isCompactDimension(WindowDimension.Height)
    val imageSize = if (isCompactHeight) qrSizeCompact else qrSize
    val imagePadding = if (isCompactHeight) paddingSmall else paddingDefault

    val onShare = fun () {
        context.shareText(subject = null, text = shareText, chooserTitle = shareTitle)
    }

    val onCopyClick = fun () {
        copyText?.let { clipboard.copy(it) }
    }

    Scene(
        title = stringResource(R.string.wallet_receive),
        onClose = onCancel,
        closeIcon = closeIcon,
        actions = {
            IconButton(onShare) {
                Icon(AppIcons.Share, shareTitle)
            }
        },
        mainAction = {
            Column {
                onSelectNetwork?.let {
                    ChainItem(
                        row = chainRow,
                        listPosition = ListPosition.Single,
                        paddingHorizontal = space0,
                        trailing = { DataBadgeChevron() },
                        onClick = it,
                    )
                    Spacer(modifier = Modifier.size(paddingDefault))
                }
                MainActionButton(onClick = onCopyClick) {
                    Row(
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(paddingHalfSmall),
                    ) {
                        Icon(AppIcons.ContentCopy, stringResource(R.string.common_copy))
                        Text(stringResource(R.string.common_copy))
                    }
                }
            }
        },
    ) {
        if (assetInfo.account.address.isEmpty()) {
            return@Scene
        }
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(imagePadding, Alignment.CenterVertically),
        ) {
            CenteredListHead(
                title = header.asset.name,
                subtitle = header.subtitleSymbol,
                bottomPadding = space0,
                leading = { HeaderIcon(header.icon) },
            )
            ElevatedCard(
                modifier = Modifier.width(imageSize),
                elevation = CardDefaults.cardElevation(defaultElevation = qrCardElevation),
                colors = CardDefaults.cardColors(
                    containerColor = MaterialTheme.colorScheme.background,
                    contentColor = MaterialTheme.colorScheme.onSurface,
                ),
            ) {
                Box(
                    modifier = Modifier
                        .widthIn(qrMinSize, imageSize)
                        .aspectRatio(1f)
                        .padding(imagePadding)
                        .clip(MaterialTheme.shapes.small)
                        .background(Color.White)
                        .clickable(onCopyClick)
                        .padding(paddingHalfSmall),
                ) {
                    rememberQRCodePainter(
                        content = assetInfo.account.address,
                        size = qrSize,
                    )?.let { painter ->
                        Image(
                            modifier = Modifier.fillMaxSize(),
                            painter = painter,
                            contentDescription = stringResource(R.string.common_copy),
                            contentScale = ContentScale.FillWidth,
                        )
                    }
                }
                Text(
                    modifier = Modifier
                        .width(imageSize)
                        .padding(horizontal = imagePadding)
                        .clickable(onCopyClick)
                        .testTag(assetInfo.account.address),
                    text = assetInfo.account.address,
                    textAlign = TextAlign.Center,
                    color = MaterialTheme.colorScheme.secondary,
                    fontWeight = FontWeight.Medium,
                    style = MaterialTheme.typography.bodyMedium,
                )
                Spacer(modifier = Modifier.size(imagePadding))
            }
            Text(
                modifier = Modifier.width(imageSize),
                text = remember(warning) { parseMarkdownToAnnotatedString(warning) },
                textAlign = TextAlign.Center,
                color = MaterialTheme.colorScheme.secondary,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}
