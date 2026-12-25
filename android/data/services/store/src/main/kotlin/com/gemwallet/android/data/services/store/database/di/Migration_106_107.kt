package com.gemwallet.android.data.services.store.database.di

import androidx.room.migration.Migration
import androidx.sqlite.db.SupportSQLiteDatabase

object Migration_106_107 : Migration(106, 107) {
    override fun migrate(db: SupportSQLiteDatabase) {
        db.removeDeprecatedChains(listOf("abstract"))
    }
}
