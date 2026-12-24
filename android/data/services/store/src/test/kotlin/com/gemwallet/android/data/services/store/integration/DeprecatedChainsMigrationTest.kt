package com.gemwallet.android.data.services.store.integration

import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gemwallet.android.data.services.store.database.di.Migration_104_105
import com.gemwallet.android.data.services.store.database.di.Migration_106_107
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class DeprecatedChainsMigrationTest {
    private val testDb = "deprecated-chains-migration-test"

    @get:Rule
    val helper = gemDatabaseMigrationTestHelper()

    @Before
    fun setUp() {
        InstrumentationRegistry.getInstrumentation().targetContext.deleteDatabase(testDb)
    }

    @Test
    fun blastLeavesOnlyKeyWalletAccounts() = assertLeavesOnlyKeyWalletAccounts("blast", Migration_104_105)

    @Test
    fun abstractLeavesOnlyKeyWalletAccounts() = assertLeavesOnlyKeyWalletAccounts("abstract", Migration_106_107)

    private fun assertLeavesOnlyKeyWalletAccounts(removedChain: String, migration: Migration) {
        helper.createDatabase(testDb, migration.startVersion).use { database ->
            database.insertWallet("multicoin", "Multicoin")
            database.insertWallet("view_${removedChain}_0xview", "View")
            database.insertWallet("privateKey_${removedChain}_0xkey", "PrivateKey")
            listOf(
                "ethereum" to "ethereum",
                removedChain to removedChain,
                "${removedChain}_0xtoken" to removedChain,
                "sei" to "sei",
                "seievm" to "seievm",
                "seievm_0xtoken" to "seievm",
            ).forEach { (assetId, chain) -> database.insertAsset(assetId, chain) }
            listOf(
                "multicoin" to "ethereum",
                "multicoin" to removedChain,
                "multicoin" to "sei",
                "multicoin" to "seievm",
                "view_${removedChain}_0xview" to removedChain,
                "privateKey_${removedChain}_0xkey" to removedChain,
            ).forEach { (walletId, chain) -> database.insertAccount(walletId, chain) }
            listOf(removedChain, "${removedChain}_0xtoken", "sei", "seievm", "seievm_0xtoken").forEach { database.insertPrice(it) }
            listOf("${removedChain}_0xtoken", "sei", "seievm_0xtoken").forEach { database.insertTransaction(it) }
            listOf("${removedChain}_0xtoken", "seievm_0xtoken").forEach { database.insertBalance(it) }
        }

        helper.runMigrationsAndValidate(testDb, migration.endVersion, true, migration).use { database ->
            assertEquals(listOf(listOf("multicoin"), listOf("privateKey_${removedChain}_0xkey")), database.rows("SELECT id FROM wallets ORDER BY id"))
            assertEquals(
                listOf(listOf("multicoin", "ethereum"), listOf("multicoin", "sei"), listOf("multicoin", "seievm"), listOf("privateKey_${removedChain}_0xkey", removedChain)),
                database.rows("SELECT wallet_id, chain FROM accounts ORDER BY wallet_id, chain"),
            )
            assertEquals(
                listOf(listOf(removedChain), listOf("ethereum"), listOf("sei"), listOf("seievm"), listOf("seievm_0xtoken")),
                database.rows("SELECT id FROM asset ORDER BY id"),
            )
            assertEquals(listOf(listOf("sei"), listOf("seievm"), listOf("seievm_0xtoken")), database.rows("SELECT asset_id FROM prices ORDER BY asset_id"))
            assertEquals(listOf(listOf("sei"), listOf("seievm_0xtoken")), database.rows("SELECT assetId FROM transactions ORDER BY assetId"))
            assertEquals(listOf(listOf("seievm_0xtoken")), database.rows("SELECT asset_id FROM balances"))
            assertEquals(emptyList<List<String?>>(), database.rows("PRAGMA foreign_key_check"))
        }
    }

    private fun SupportSQLiteDatabase.insertWallet(id: String, type: String) {
        execSQL("INSERT INTO wallets (id, name, type, position, pinned, `index`, source) VALUES (?, 'Wallet', ?, 0, 0, 0, 'Import')", arrayOf(id, type))
    }

    private fun SupportSQLiteDatabase.insertAsset(id: String, chain: String) {
        execSQL(
            "INSERT INTO asset (id, name, symbol, decimals, type, chain, is_enabled, is_buy_enabled, is_sell_enabled, is_swap_enabled, is_stake_enabled, rank) " +
                "VALUES (?, 'Asset', 'AST', 18, 'NATIVE', ?, 1, 0, 0, 0, 0, 0)",
            arrayOf(id, chain),
        )
    }

    private fun SupportSQLiteDatabase.insertAccount(walletId: String, chain: String) {
        execSQL("INSERT INTO accounts (wallet_id, derivation_path, address, chain) VALUES (?, 'm/44', 'address', ?)", arrayOf(walletId, chain))
    }

    private fun SupportSQLiteDatabase.insertPrice(assetId: String) {
        execSQL("INSERT INTO prices (asset_id, value, usd_value, day_changed, currency) VALUES (?, 1.0, 1.0, 0.0, 'USD')", arrayOf(assetId))
    }

    private fun SupportSQLiteDatabase.insertBalance(assetId: String) {
        execSQL(
            "INSERT INTO balances (asset_id, wallet_id, available, available_amount, frozen, frozen_amount, locked, locked_amount, staked, staked_amount, pending, pending_amount, " +
                "rewards, rewards_amount, reserved, reserved_amount, withdrawable, withdrawableAmount, total_amount, is_active, is_pinned, is_visible) " +
                "VALUES (?, 'multicoin', '1', 1.0, '0', 0.0, '0', 0.0, '0', 0.0, '0', 0.0, '0', 0.0, '0', 0.0, '0', 0.0, 1.0, 1, 0, 1)",
            arrayOf(assetId),
        )
    }

    private fun SupportSQLiteDatabase.insertTransaction(assetId: String) {
        execSQL(
            "INSERT INTO transactions (id, walletId, hash, assetId, feeAssetId, owner, recipient, state, type, blockNumber, sequence, fee, value, direction, createdAt, updatedAt) " +
                "VALUES (?, 'multicoin', ?, ?, ?, 'owner', 'recipient', 'confirmed', 'transfer', '1', '1', '1', '1', 'outgoing', 1, 1)",
            arrayOf("${assetId}_hash", "hash_$assetId", assetId, assetId),
        )
    }
}
