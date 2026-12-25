package com.gemwallet.android

import android.util.Log
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import com.gemwallet.android.application.IoDispatcher
import com.gemwallet.android.application.session.cases.GetSession
import com.gemwallet.android.data.coordinators.wallet_connect.WalletConnectCoordinator
import com.gemwallet.android.data.services.gemstone.connection.ConnectionStatusObserver
import com.gemwallet.android.data.services.gemstone.device.DeviceObserverService
import com.gemwallet.android.data.services.gemstone.lightning.LightningSessionObserver
import com.gemwallet.android.data.services.gemstone.perpetual.HyperliquidObserverService
import com.gemwallet.android.data.services.gemstone.stream.StreamObserverService
import com.gemwallet.android.data.services.gemstone.transactions.TransactionStatusService
import com.gemwallet.android.ext.runCatchingCancellable
import com.gemwallet.android.ext.toGem
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import uniffi.gemstone.GemAppStartFailure
import uniffi.gemstone.GemAppStartServiceInterface
import uniffi.gemstone.GemDeviceKeyServiceInterface
import javax.inject.Inject
import javax.inject.Singleton

@Singleton
class AppLifecycleCoordinator @Inject constructor(
    private val deviceObserver: DeviceObserverService,
    private val streamObserver: StreamObserverService,
    private val hyperliquidObserver: HyperliquidObserverService,
    private val connectionStatusObserver: ConnectionStatusObserver,
    private val transactionStatusService: TransactionStatusService,
    private val walletConnectCoordinator: WalletConnectCoordinator,
    private val lightningSessionObserver: LightningSessionObserver,
    private val deviceKeyService: GemDeviceKeyServiceInterface,
    private val appStartService: GemAppStartServiceInterface,
    private val getSession: GetSession,
    @IoDispatcher ioDispatcher: CoroutineDispatcher,
) : DefaultLifecycleObserver {
    private val scope = CoroutineScope(SupervisorJob() + ioDispatcher)
    private var launchJob: Job? = null

    override fun onCreate(owner: LifecycleOwner) {
        loadDeviceKey()
    }

    override fun onStart(owner: LifecycleOwner) {
        deviceObserver.start()
        streamObserver.start()
        hyperliquidObserver.start()
        connectionStatusObserver.start()
        transactionStatusService.start()
        walletConnectCoordinator.start()
        if (launchJob != null) lightningSessionObserver.openLightning()
        launch()
    }

    override fun onStop(owner: LifecycleOwner) {
        deviceObserver.stop()
        streamObserver.stop()
        hyperliquidObserver.stop()
        connectionStatusObserver.stop()
        transactionStatusService.stop()
        walletConnectCoordinator.stop()
    }

    private fun loadDeviceKey() {
        scope.launch {
            runCatchingCancellable { deviceKeyService.deviceId() }
                .onFailure { Log.e(TAG, "device key load failed", it) }
        }
    }

    private fun launch() {
        if (launchJob != null) return
        launchJob = scope.launch {
            launch { appStartService.run().forEach(::logFailure) }
            getSession()
                .distinctUntilChangedBy { it?.wallet?.id }
                .filterNotNull()
                .collectLatest {
                    lightningSessionObserver.openLightning()
                    val wallet = it.wallet.toGem()
                    appStartService.setupWallet(wallet).forEach(::logFailure)
                    appStartService.refreshWallet(wallet).forEach(::logFailure)
                }
        }
    }

    private fun logFailure(failure: GemAppStartFailure) {
        Log.e(TAG, "${failure.step} failed: ${failure.message}")
    }

    private companion object {
        const val TAG = "AppLifecycle"
    }
}
