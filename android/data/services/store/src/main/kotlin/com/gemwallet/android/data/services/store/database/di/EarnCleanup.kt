package com.gemwallet.android.data.services.store.database.di

import androidx.room.RoomDatabase
import androidx.sqlite.db.SupportSQLiteDatabase

object EarnCleanup : RoomDatabase.Callback() {
    override fun onOpen(db: SupportSQLiteDatabase) {
        db.execSQL("DELETE FROM stake_validators WHERE providerType = 'Earn'")
        db.execSQL(
            """
            UPDATE balances SET
                earn = '0',
                earn_amount = 0,
                total_amount = available_amount + frozen_amount + locked_amount + staked_amount + pending_amount + rewards_amount
            WHERE earn_amount != 0
            """.trimIndent(),
        )
    }
}
