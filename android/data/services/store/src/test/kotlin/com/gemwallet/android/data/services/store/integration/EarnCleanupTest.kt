package com.gemwallet.android.data.services.store.integration

import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gemwallet.android.data.services.store.database.di.EarnCleanup
import com.gemwallet.android.data.services.store.database.entities.DbAsset
import com.gemwallet.android.data.services.store.database.entities.DbBalance
import com.gemwallet.android.data.services.store.database.entities.DbWallet
import com.gemwallet.android.data.services.store.database.entities.toRecord
import com.gemwallet.android.data.services.store.database.mockGemDatabase
import com.gemwallet.android.testkit.mockDelegationBase
import com.gemwallet.android.testkit.mockDelegationValidator
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.AssetType
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.WalletId
import com.wallet.core.primitives.WalletSource
import com.wallet.core.primitives.WalletType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class EarnCleanupTest {
    private val database = mockGemDatabase()
    private val wallet = WalletId("wallet-1")
    private val ethereum = AssetId(Chain.Ethereum)

    @After
    fun tearDown() = database.close()

    @Test
    fun openingRemovesStoredEarnAndKeepsStakes() = runBlocking(Dispatchers.IO) {
        val stake = mockDelegationValidator(chain = Chain.Ethereum, id = "everstake").toRecord()
        val earn = mockDelegationValidator(chain = Chain.Ethereum, id = "yo").toRecord().copy(providerType = "Earn")
        database.walletsDao().insert(DbWallet(id = wallet.id, name = "Wallet", domainName = null, type = WalletType.Multicoin, position = 0, pinned = false, index = 0, source = WalletSource.Import))
        database.assetsDao().insert(DbAsset(id = "ethereum", chain = Chain.Ethereum, name = "Ethereum", symbol = "ETH", decimals = 18, type = AssetType.NATIVE))
        database.balancesDao().insertIgnore(DbBalance(assetId = "ethereum", walletId = wallet.id, availableAmount = 2.0, earn = "4", earnAmount = 4.0, totalAmount = 6.0, isVisible = true, updatedAt = 0))
        database.stakeDao().upsertValidators(listOf(stake, earn))
        database.stakeDao().upsertDelegations(listOf("everstake", "yo").map { mockDelegationBase(assetId = ethereum, delegationId = it, validatorId = it).toRecord(it, wallet) })

        EarnCleanup.onOpen(database.openHelper.writableDatabase)

        assertEquals(listOf("everstake"), database.stakeDao().getValidators(ethereum).first().map { it.validatorId })
        assertEquals(listOf("everstake"), database.stakeDao().getDelegationIds(wallet, ethereum))
        assertEquals(2.0, database.balancesDao().getByAssets(wallet.id, listOf("ethereum")).single().totalAmount, 0.0)
    }
}
