package com.gemwallet.android.domains.asset

import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toPrimitives
import com.wallet.core.primitives.Asset
import com.wallet.core.primitives.AssetBasic
import uniffi.gemstone.GemAssetConfigService

val Asset.defaultBasic: AssetBasic
    get() = GemAssetConfigService().use { it.defaultAssetBasic(toGem()).toPrimitives() }
