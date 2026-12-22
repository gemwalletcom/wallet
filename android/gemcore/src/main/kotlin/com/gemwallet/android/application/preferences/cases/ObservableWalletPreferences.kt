package com.gemwallet.android.application.preferences.cases

import kotlinx.coroutines.flow.Flow

interface ObservableWalletPreferences {
    fun initialLoadChanges(): Flow<Unit>
}
