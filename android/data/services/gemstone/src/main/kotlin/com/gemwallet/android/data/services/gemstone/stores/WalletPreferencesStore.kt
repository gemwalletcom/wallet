package com.gemwallet.android.data.services.gemstone.stores

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import uniffi.gemstone.GemServiceException
import uniffi.gemstone.GemWalletPreferencesStore

class GemstoneWalletPreferencesStore(private val context: Context) : GemWalletPreferencesStore {
    override fun get(walletId: String, key: String): String? = preferences(walletId).getString(key, null)

    override fun set(walletId: String, key: String, value: String) {
        val preferences = preferences(walletId)
        val previous = preferences.getString(key, null)
        if (preferences.edit().putString(key, value).commit()) return
        preferences.edit().putString(key, previous).commit()
        throw GemServiceException.Platform("wallet preferences write failed")
    }

    override fun deletePreferences(walletId: String) = preferences(walletId).edit { clear() }

    private fun preferences(walletId: String): SharedPreferences = context.getSharedPreferences("wallet_preferences_${walletId}_v2", Context.MODE_PRIVATE)
}
