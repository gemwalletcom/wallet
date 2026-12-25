package com.gemwallet.android.ext

import com.wallet.core.primitives.Account
import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.Wallet
import com.wallet.core.primitives.WalletListItem
import uniffi.gemstone.GemAssetConfigService

fun Wallet.getAccount(chain: Chain): Account? = accounts.firstOrNull { it.chain == chain }

fun Wallet.getAccount(assetId: AssetId): Account? = getAccount(assetId.chain)

val Wallet.chainIds: List<String> get() = accounts.map { it.chain.string }

val Wallet.listItem: WalletListItem get() = WalletListItem(id = id, name = name, index = index, isPinned = isPinned, imageUrl = imageUrl)

val HypercoreUSDC: Asset = requireNotNull(GemAssetConfigService().use { it.defaultAsset(Chain.HyperCore.string, AssetType.PERPETUAL.toGem()) }) {
    "Missing perpetual default asset for HyperCore"
}.toPrimitives()
