package com.gemwallet.android.features.explore.viewmodels

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.gemwallet.android.application.IoDispatcher
import com.gemwallet.android.application.connection.cases.ObserveRefreshInterval
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ext.toPrimitives
import com.gemwallet.android.ui.models.ChartUIState
import com.wallet.core.primitives.ChartPeriod
import dagger.assisted.Assisted
import dagger.assisted.AssistedFactory
import dagger.assisted.AssistedInject
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.gemstone.GemChartSession
import uniffi.gemstone.GemExploreServiceInterface
import uniffi.gemstone.GemRefreshKind
import uniffi.gemstone.MarketMetric

@HiltViewModel(assistedFactory = MarketChartViewModel.Factory::class)
class MarketChartViewModel @AssistedInject constructor(
    @Assisted private val metric: MarketMetric,
    private val service: GemExploreServiceInterface,
    observeRefreshInterval: ObserveRefreshInterval,
    @param:IoDispatcher private val ioDispatcher: CoroutineDispatcher,
) : ViewModel() {

    private val session = MutableStateFlow(service.newChartSession(metric))

    val refreshIntervalMillis = observeRefreshInterval.refreshIntervalMillis(GemRefreshKind.Chart)
        .stateIn(viewModelScope, SharingStarted.Eagerly, 0L)

    val chartUIState: StateFlow<ChartUIState> = session
        .map { it.chartUIState() }
        .flowOn(ioDispatcher)
        .stateIn(viewModelScope, SharingStarted.Eagerly, session.value.chartUIState())

    init {
        viewModelScope.launch {
            session.map { it.request() }.distinctUntilChanged().filterNotNull().collectLatest { load() }
        }
    }

    fun setPeriod(period: ChartPeriod) = session.update { it.onSelectPeriod(period.toGem()) }

    fun refresh() = session.update { it.onRefresh() }

    fun onZoom(magnification: Float, anchor: Float) = session.update { it.onZoom(magnification.toDouble(), anchor.toDouble()) }

    fun onPan(fraction: Float) = session.update { it.onPan(fraction.toDouble()) }

    private suspend fun load() {
        val current = session.value
        val result = withContext(ioDispatcher) { service.loadChart(metric, current.period, current.currency) }
        session.update { it.onResult(result) }
    }

    private fun GemChartSession.chartUIState(): ChartUIState = ChartUIState(period = period.toPrimitives(), periods = periods().map { it.toPrimitives() }, phase = service.chartPhase(this))

    @AssistedFactory
    interface Factory {
        fun create(metric: MarketMetric): MarketChartViewModel
    }
}
