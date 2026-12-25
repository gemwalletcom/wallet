package com.gemwallet.android.features.perpetuals.presents.perpetuals

import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.foundation.text.input.clearText
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.tooling.preview.Preview
import com.gemwallet.android.ext.HypercoreUSDC
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.features.assets.presents.select.recentAssets
import com.gemwallet.android.features.perpetuals.presents.components.PerpetualListItem
import com.gemwallet.android.features.perpetuals.presents.components.previewPerpetual
import com.gemwallet.android.features.perpetuals.viewmodels.models.PerpetualPositionRowUIModel
import com.gemwallet.android.model.text
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.SearchBar
import com.gemwallet.android.ui.components.clickable
import com.gemwallet.android.ui.components.empty.EmptyContentView
import com.gemwallet.android.ui.components.list_head.AssetHeadActions
import com.gemwallet.android.ui.components.list_head.ValueListHead
import com.gemwallet.android.ui.components.list_item.AssetListItem
import com.gemwallet.android.ui.components.list_item.AssetSectionHeaderItem
import com.gemwallet.android.ui.components.list_item.SubheaderItem
import com.gemwallet.android.ui.components.list_item.listItem
import com.gemwallet.android.ui.components.list_item.property.DataBadgeChevron
import com.gemwallet.android.ui.components.list_item.property.itemsPositioned
import com.gemwallet.android.ui.components.screen.PullToRefreshBox
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.localization.stringRes
import com.gemwallet.android.ui.theme.Spacer16
import com.gemwallet.android.ui.theme.WalletTheme
import com.gemwallet.android.ui.theme.space0
import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.PerpetualId
import uniffi.gemstone.GemAssetSectionKind
import uniffi.gemstone.GemHeaderActions
import uniffi.gemstone.GemHeaderButton
import uniffi.gemstone.GemHeaderButtonAction
import uniffi.gemstone.GemHeaderButtonKind
import uniffi.gemstone.GemListPhase
import uniffi.gemstone.GemLocalizedText
import uniffi.gemstone.GemPerpetualMarketItem
import uniffi.gemstone.GemPerpetualMarketSection
import uniffi.gemstone.GemPerpetualMarketView
import uniffi.gemstone.GemValueHeader

@Composable
internal fun PerpetualsScene(
    isRefreshing: Boolean,
    balanceHeader: GemValueHeader?,
    positions: List<PerpetualPositionRowUIModel>,
    unpinnedPerpetuals: List<GemPerpetualMarketItem>,
    pinnedPerpetuals: List<GemPerpetualMarketItem>,
    recent: List<Asset> = emptyList(),
    query: TextFieldState,
    marketView: GemPerpetualMarketView,
    isSearching: Boolean,
    onAction: (PerpetualsAction) -> Unit,
    snackbar: SnackbarHostState = remember { SnackbarHostState() },
) {
    val longPressedAsset = remember { mutableStateOf<PerpetualId?>(null) }

    Scene(
        snackbar = snackbar,
        titleContent = {
            if (isSearching) {
                SearchBar(
                    query = query,
                    modifier = Modifier.listItem(com.gemwallet.android.ui.models.ListPosition.Single, paddingHorizontal = space0),
                    autoFocus = true,
                )
            } else {
                Text(stringResource(R.string.perpetuals_title))
            }
        },
        onClose = {
            if (isSearching) {
                query.clearText()
                onAction(PerpetualsAction.SetSearching(false))
            } else {
                onAction(PerpetualsAction.Close)
            }
        },
        actions = {
            if (!isSearching) {
                IconButton(onClick = { onAction(PerpetualsAction.SetSearching(true)) }) {
                    Icon(imageVector = AppIcons.Search, contentDescription = stringResource(android.R.string.search_go))
                }
            }
        },
    ) {
        PullToRefreshBox(
            isRefreshing = isRefreshing,
            onRefresh = { onAction(PerpetualsAction.Refresh) },
        ) {
            val onSelectRecent: (Asset) -> Unit = { asset -> onAction(PerpetualsAction.OpenRecent(asset)) }
            val onOpenRecentsSheet: () -> Unit = { onAction(PerpetualsAction.OpenRecentsSheet) }
            LazyColumn(
                modifier = Modifier.fillMaxSize(),
            ) {
                marketView.sections.forEach { section ->
                    when (section) {
                        GemPerpetualMarketSection.HEADER -> if (balanceHeader != null) {
                            item {
                                ValueListHead(
                                    header = balanceHeader,
                                    onClick = { onAction(PerpetualsAction.OpenPortfolio) },
                                ) {
                                    AssetHeadActions(balanceHeader.actions ?: return@ValueListHead) { action ->
                                        when (action) {
                                            GemHeaderButtonAction.Deposit -> onAction(PerpetualsAction.Deposit)

                                            is GemHeaderButtonAction.Withdraw -> onAction(PerpetualsAction.Withdraw(action.asset.toPrimitives().id))

                                            is GemHeaderButtonAction.Send, is GemHeaderButtonAction.Receive, is GemHeaderButtonAction.Buy, is GemHeaderButtonAction.Swap,
                                            GemHeaderButtonAction.SendCollectible, GemHeaderButtonAction.CollectibleMenu,
                                            -> Unit
                                        }
                                    }
                                }
                            }
                        }

                        GemPerpetualMarketSection.RECENTS -> recentAssets(
                            items = recent,
                            onSelect = onSelectRecent,
                            onOpenRecentsSheet = onOpenRecentsSheet,
                        )

                        GemPerpetualMarketSection.POSITIONS -> {
                            section.stringRes()?.let { title -> item { SubheaderItem(title) } }
                            itemsPositioned(positions) { position, item ->
                                AssetListItem(
                                    row = item.row,
                                    listPosition = position,
                                    modifier = Modifier.clickable { onAction(PerpetualsAction.OpenPerpetual(item.asset)) },
                                    accessory = { DataBadgeChevron() },
                                )
                            }
                        }

                        GemPerpetualMarketSection.PINNED -> {
                            item {
                                Spacer16()
                                AssetSectionHeaderItem(GemAssetSectionKind.PINNED)
                            }
                            itemsPositioned(pinnedPerpetuals, key = { _, item -> "pinned-${item.data.perpetual.id}" }) { position, item ->
                                PerpetualListItem(
                                    item = item,
                                    listPosition = position,
                                    longPressState = longPressedAsset,
                                    onTogglePin = { onAction(PerpetualsAction.TogglePin(it)) },
                                    onClick = { onAction(PerpetualsAction.OpenPerpetual(item.data.asset.toPrimitives())) },
                                )
                            }
                        }

                        GemPerpetualMarketSection.MARKETS -> {
                            section.stringRes()?.let { title -> item { SubheaderItem(title) } }
                            itemsPositioned(unpinnedPerpetuals, key = { _, item -> "markets-${item.data.perpetual.id}" }) { position, item ->
                                PerpetualListItem(
                                    item = item,
                                    listPosition = position,
                                    longPressState = longPressedAsset,
                                    onTogglePin = { onAction(PerpetualsAction.TogglePin(it)) },
                                    onClick = { onAction(PerpetualsAction.OpenPerpetual(item.data.asset.toPrimitives())) },
                                )
                            }
                        }
                    }
                }
                (marketView.phase as? GemListPhase.Empty)?.let { empty ->
                    item {
                        EmptyContentView(
                            state = empty.state,
                            modifier = Modifier
                                .animateItem()
                                .fillParentMaxSize(),
                        )
                    }
                }
            }
        }
    }
}

@Composable
@Preview
fun PreviewPerpetualsScene() {
    WalletTheme {
        PerpetualsScene(
            isRefreshing = false,
            query = androidx.compose.foundation.text.input.TextFieldState(),
            marketView = GemPerpetualMarketView(sections = emptyList(), phase = GemListPhase.Rows),
            isSearching = false,
            balanceHeader = GemValueHeader(
                icon = null,
                title = GemLocalizedText.Text("$137,000.00"),
                subtitle = null,
                subtitleIcon = null,
                actions = GemHeaderActions.Buttons(
                    listOf(
                        GemHeaderButton(GemHeaderButtonKind.WITHDRAW, GemHeaderButtonAction.Withdraw(HypercoreUSDC.toGem()), isEnabled = true),
                        GemHeaderButton(GemHeaderButtonKind.DEPOSIT, GemHeaderButtonAction.Deposit, isEnabled = true),
                    ),
                ),
            ),
            positions = emptyList(),
            unpinnedPerpetuals = listOf(
                previewPerpetual(
                    asset = Asset(
                        id = AssetId(Chain.Bitcoin),
                        name = "Bitcoin",
                        symbol = "BTC",
                        decimals = 8u,
                        type = AssetType.NATIVE,
                    ),
                    title = "BTC/USD",
                    price = 95420.50,
                    change = 2.5,
                    volume = "15234567890123",
                ),
                previewPerpetual(
                    asset = Asset(
                        id = AssetId(Chain.Ethereum),
                        name = "Ethereum",
                        symbol = "ETH",
                        decimals = 18u,
                        type = AssetType.NATIVE,
                    ),
                    title = "ETH/USD",
                    price = 3625.75,
                    change = 1.8,
                    volume = "8456789012345",
                ),
                previewPerpetual(
                    asset = Asset(
                        id = AssetId(Chain.Solana),
                        name = "Solana",
                        symbol = "SOL",
                        decimals = 9u,
                        type = AssetType.NATIVE,
                    ),
                    title = "SOL/USD",
                    price = 235.40,
                    change = -0.5,
                    volume = "3123847573745",
                ),
                previewPerpetual(
                    asset = Asset(
                        id = AssetId(Chain.AvalancheC),
                        name = "Avalanche",
                        symbol = "AVAX",
                        decimals = 18u,
                        type = AssetType.NATIVE,
                    ),
                    title = "AVAX/USD",
                    price = 41.85,
                    change = 4.1,
                    volume = "1234567890123",
                ),
                previewPerpetual(
                    asset = Asset(
                        id = AssetId(Chain.Ethereum, "0x514910771af9ca656af840dff83e8264ecf986ca"),
                        name = "Chainlink",
                        symbol = "LINK",
                        decimals = 18u,
                        type = AssetType.ERC20,
                    ),
                    title = "LINK/USD",
                    price = 21.45,
                    change = 2.7,
                    volume = "987654321098",
                ),
            ),
            pinnedPerpetuals = listOf(
                previewPerpetual(
                    asset = Asset(
                        id = AssetId(Chain.Bitcoin),
                        name = "Bitcoin",
                        symbol = "BTC",
                        decimals = 8u,
                        type = AssetType.NATIVE,
                    ),
                    title = "BTC/USD",
                    price = 95420.50,
                    change = 2.5,
                    volume = "15234567890123",
                ),
                previewPerpetual(
                    asset = Asset(
                        id = AssetId(Chain.Ethereum),
                        name = "Ethereum",
                        symbol = "ETH",
                        decimals = 18u,
                        type = AssetType.NATIVE,
                    ),
                    title = "ETH/USD",
                    price = 3625.75,
                    change = 1.8,
                    volume = "8456789012345",
                ),
            ),
            onAction = {},
        )
    }
}
