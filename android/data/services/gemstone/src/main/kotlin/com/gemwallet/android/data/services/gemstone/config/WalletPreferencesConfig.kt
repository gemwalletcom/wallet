package com.gemwallet.android.data.services.gemstone.config

import com.gemwallet.android.application.preferences.cases.ObservableWalletPreferences
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableSharedFlow
import uniffi.gemstone.GemInitialLoadObserver
import uniffi.gemstone.GemWalletPreferencesServiceInterface

class WalletPreferencesConfig(walletPreferencesService: GemWalletPreferencesServiceInterface) : ObservableWalletPreferences {

    private val initialLoad = MutableSharedFlow<Unit>(replay = 1, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    init {
        walletPreferencesService.setInitialLoadObserver(
            object : GemInitialLoadObserver {
                override fun onInitialLoadChanged() {
                    initialLoad.tryEmit(Unit)
                }
            },
        )
        initialLoad.tryEmit(Unit)
    }

    override fun initialLoadChanges(): Flow<Unit> = initialLoad
}
