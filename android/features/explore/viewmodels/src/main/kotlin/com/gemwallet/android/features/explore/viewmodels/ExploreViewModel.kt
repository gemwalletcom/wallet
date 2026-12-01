package com.gemwallet.android.features.explore.viewmodels

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.IoDispatcher
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.ext.toGem
import com.wallet.core.primitives.Wallet
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gemstone.GemExplore
import uniffi.gemstone.GemExploreServiceInterface
import uniffi.gemstone.GemLoadState
import javax.inject.Inject

@HiltViewModel
class ExploreViewModel @Inject constructor(private val getSession: GetSession, private val service: GemExploreServiceInterface, @param:IoDispatcher private val ioDispatcher: CoroutineDispatcher) : ViewModel() {

    private val exploreState = MutableStateFlow(GemExplore(state = GemLoadState.Loading, sections = emptyList()))
    val explore: StateFlow<GemExplore> = exploreState.asStateFlow()

    private val refreshingState = MutableStateFlow(false)
    val isRefreshing: StateFlow<Boolean> = refreshingState.asStateFlow()

    init {
        viewModelScope.launch {
            getSession().filterNotNull()
                .distinctUntilChangedBy { it.wallet.id to it.currency }
                .collectLatest { load(it.wallet) }
        }
    }

    fun refresh() {
        val wallet = getSession().value?.wallet ?: return
        viewModelScope.launch {
            refreshingState.value = true
            try {
                load(wallet)
            } finally {
                refreshingState.value = false
            }
        }
    }

    private suspend fun load(wallet: Wallet) {
        exploreState.value = withContext(ioDispatcher) { service.refresh(wallet.toGem(), exploreState.value) }
    }
}
