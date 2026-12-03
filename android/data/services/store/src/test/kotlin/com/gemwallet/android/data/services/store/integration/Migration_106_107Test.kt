package com.gemwallet.android.data.services.store.integration

import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import com.gemwallet.android.data.services.store.database.di.Migration_106_107
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class Migration_106_107Test {
    private val testDb = "migration-106-107-test"

    @get:Rule
    val helper = gemDatabaseMigrationTestHelper()

    @Before
    fun setUp() {
        InstrumentationRegistry.getInstrumentation().targetContext.deleteDatabase(testDb)
    }

    @Test
    fun migrationKeepsTransactionsAndReplacesTheEstimateWithStateDetails() {
        val columns = "recordId, id, walletId, hash, assetId, feeAssetId, owner, recipient, contract, metadata, state, type, blockNumber, sequence, fee, value, payload, direction, createdAt, updatedAt"
        val original = helper.createDatabase(testDb, 106).use { database ->
            database.execSQL("INSERT INTO wallets (id, name, type, position, pinned, `index`, source) VALUES ('wallet-1', 'Wallet', 'multicoin', 0, 0, 0, 'Import')")
            database.execSQL(
                "INSERT INTO transactions ($columns, estimatedConfirmationInSeconds) VALUES (7, 'bitcoin_hash', 'wallet-1', 'hash', 'bitcoin', 'bitcoin', 'sender', 'recipient', 'contract', 'metadata', 'pending', 'transfer', '123', '7', '25', '1000', 'memo', 'outgoing', 1234, 5678, 600)",
            )
            database.rows("SELECT $columns FROM transactions")
        }

        helper.runMigrationsAndValidate(testDb, 107, true, Migration_106_107).use { database ->
            assertEquals(original, database.rows("SELECT $columns FROM transactions"))
            assertEquals(listOf(listOf(null)), database.rows("SELECT stateDetails FROM transactions"))
            assertEquals(emptyList<List<String?>>(), database.rows("PRAGMA foreign_key_check"))
        }
    }
}
