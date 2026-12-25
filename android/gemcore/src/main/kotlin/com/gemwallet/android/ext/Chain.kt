package com.gemwallet.android.ext

import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.Chain
import uniffi.gemstone.ChainAsset
import uniffi.gemstone.ChainConfig
import uniffi.gemstone.Config
import uniffi.gemstone.GemAssetConfigService

private fun Chain.chainAsset(): ChainAsset = GemAssetConfigService().use { it.chainAsset(string) }

fun Chain.chainConfig(): ChainConfig = Config().use { it.getChainConfig(string) }

fun Chain.asset(): Asset = chainAsset().asset.toPrimitives()

fun Chain.networkName(): String = chainAsset().networkName

fun Chain.isMemoSupport() = chainConfig().isMemoSupported

fun uniffi.gemstone.Chain.requireChain(): Chain = requireNotNull(Chain.entries.firstOrNull { it.string == this }) { "unknown chain: $this" }
