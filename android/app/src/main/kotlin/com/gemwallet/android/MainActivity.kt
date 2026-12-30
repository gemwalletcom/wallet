package com.gemwallet.android

import android.Manifest
import android.app.ActivityManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.PixelFormat
import android.os.Build
import android.os.Bundle
import android.view.View
import android.view.ViewTreeObserver
import android.view.WindowManager
import android.view.inspector.WindowInspector
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.toArgb
import androidx.core.net.toUri
import androidx.core.splashscreen.SplashScreen.Companion.installSplashScreen
import androidx.fragment.app.FragmentActivity
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.lifecycleScope
import androidx.lifecycle.repeatOnLifecycle
import com.gemwallet.android.application.notifications.NotificationPermissionRequests
import com.gemwallet.android.application.security.PasswordAuthRequests
import com.gemwallet.android.application.security.cases.AuthRequester
import com.gemwallet.android.application.wallet_connect.ActiveWalletConnectRequest
import com.gemwallet.android.data.services.gemstone.connection.ConnectionStatusObserver
import com.gemwallet.android.ext.GemConstants
import com.gemwallet.android.features.settings.viewmodels.lock.LockViewModel
import com.gemwallet.android.model.AuthRequest
import com.gemwallet.android.ui.AppViewModel
import com.gemwallet.android.ui.LocalChainService
import com.gemwallet.android.ui.LocalDeeplinkService
import com.gemwallet.android.ui.LocalNavigationService
import com.gemwallet.android.ui.LocalStreamConnected
import com.gemwallet.android.ui.components.ConnectionBannerState
import com.gemwallet.android.ui.components.LocalConnectionBannerState
import com.gemwallet.android.ui.localization.stringRes
import com.gemwallet.android.ui.theme.setSystemBarsAppearance
import com.gemwallet.android.ui.theme.walletSurfaceColor
import com.wallet.core.primitives.Appearance
import com.wallet.core.primitives.ConnectionComponent
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import uniffi.gemstone.GemChainService
import uniffi.gemstone.GemConnectionService
import uniffi.gemstone.GemDeeplinkService
import uniffi.gemstone.GemNavigationService
import java.util.Collections
import java.util.WeakHashMap
import javax.inject.Inject

@AndroidEntryPoint
class MainActivity :
    FragmentActivity(),
    AuthRequester {
    private val viewModel: MainViewModel by viewModels()
    private val appViewModel: AppViewModel by viewModels()
    private val lockViewModel: LockViewModel by viewModels()
    private lateinit var systemAuthenticator: SystemAuthenticator

    @Inject lateinit var connectionStatusObserver: ConnectionStatusObserver

    @Inject lateinit var connectionService: GemConnectionService

    @Inject lateinit var notificationPermissionRequests: NotificationPermissionRequests

    @Inject lateinit var passwordAuthRequests: PasswordAuthRequests

    @Inject lateinit var activeWalletConnectRequest: ActiveWalletConnectRequest

    @Inject lateinit var deeplinkService: GemDeeplinkService

    @Inject lateinit var navigationService: GemNavigationService

    @Inject lateinit var chainService: GemChainService

    private val privacyCover by lazy { PrivacyCover(lifecycleScope, ::isGemFocused) { !lockViewModel.uiState.value.isUnlocked } }
    private val watchedWindows = Collections.newSetFromMap(WeakHashMap<View, Boolean>())
    private val windowFocusListener = ViewTreeObserver.OnWindowFocusChangeListener { privacyCover.onFocusChanged(isGemFocused()) }
    private var coverView: View? = null
    private var isDarkTheme = false

    private val notificationPermission = registerForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        privacyCover.onPromptEnded()
        pendingNotificationPermission?.complete(granted)
        pendingNotificationPermission = null
    }
    private var pendingNotificationPermission: CompletableDeferred<Boolean>? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        val splashScreen = installSplashScreen()
        super.onCreate(savedInstanceState)
        splashScreen.setKeepOnScreenCondition { !appViewModel.launchReadyState.value }
        splashScreen.setOnExitAnimationListener { it.remove() }
        enableEdgeToEdge()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            window.setHideOverlayWindows(true)
        }

        systemAuthenticator = SystemAuthenticator(this, lockViewModel, privacyCover, viewModel.authRequests)
        systemAuthenticator.prepare()
        systemAuthenticator.refreshEnrollment()

        if (savedInstanceState == null) {
            viewModel.pendIntent(intent)
        }
        viewModel.maintain(isUnlocked = lockViewModel.uiState.map { it.isUnlocked })

        lifecycleScope.launch {
            privacyCover.isCovered.collect { isCovered -> if (isCovered) showCover() else hideCover() }
        }

        lifecycleScope.launch {
            lockViewModel.observeAuthRequired().collect { isLockEnabled ->
                privacyCover.isLockEnabled = isLockEnabled
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                    setRecentsScreenshotEnabled(!isLockEnabled)
                }
            }
        }

        collectWhileStarted(activeWalletConnectRequest.returns) { returnToDapp(it.redirect) }
        collectWhileStarted(notificationPermissionRequests.requests, ::requestNotificationPermission)
        collectWhileStarted(passwordAuthRequests.requests) { request ->
            requestAuth(AuthRequest.Required, onCancel = { request.complete(false) }) { request.complete(true) }
        }

        setContent {
            val state by viewModel.uiState.collectAsStateWithLifecycle()
            val lockState by lockViewModel.uiState.collectAsStateWithLifecycle()
            val pendingNavigation by viewModel.pendingNavigation.collectAsStateWithLifecycle()
            val systemAuthEnrollmentMissing by systemAuthenticator.enrollmentMissing.collectAsStateWithLifecycle()
            val connectionStatus by connectionStatusObserver.status.collectAsStateWithLifecycle()
            val streamConnected = remember {
                connectionStatusObserver.isHealthyByComponent
                    .map { it[ConnectionComponent.Stream] == true }
                    .stateIn(lifecycleScope, SharingStarted.Eagerly, false)
            }
            val connectionBannerState = remember { ConnectionBannerState() }
            LaunchedEffect(connectionStatus) {
                if (!GemConstants.connectionBannerEnabled) return@LaunchedEffect
                delay(GemConstants.connectionBannerSettleDelay)
                connectionBannerState.update(connectionStatus.stringRes()?.let(::getString))
            }
            val appearance by viewModel.appearance.collectAsStateWithLifecycle()
            val darkTheme = when (appearance) {
                Appearance.System -> isSystemInDarkTheme()
                Appearance.Light -> false
                Appearance.Dark -> true
            }
            LaunchedEffect(darkTheme) {
                isDarkTheme = darkTheme
                window.setSystemBarsAppearance(darkTheme)
                setRecentsAppearance(darkTheme)
            }

            CompositionLocalProvider(
                LocalConnectionBannerState provides connectionBannerState,
                LocalStreamConnected provides streamConnected,
                LocalDeeplinkService provides deeplinkService,
                LocalNavigationService provides navigationService,
                LocalChainService provides chainService,
            ) {
                MainContent(
                    state = state,
                    lockState = lockState,
                    darkTheme = darkTheme,
                    pendingNavigation = pendingNavigation,
                    systemAuthEnrollmentMissing = systemAuthEnrollmentMissing,
                    activeWalletConnectRequest = activeWalletConnectRequest,
                    toastEvents = viewModel.toastEvents,
                    onSystemAuthRequired = systemAuthenticator::authenticate,
                    onPendingNavigationConsumed = viewModel::consumePendingNavigation,
                    onOpenSystemAuthSettings = systemAuthenticator::openSettings,
                    onLeave = { moveTaskToBack(true) },
                    onWalletConnectError = viewModel::showWalletConnectError,
                    onErrorDismiss = viewModel::resetError,
                )
            }
            RootWarningHost(darkTheme = darkTheme, onCancel = ::finishAffinity)
        }
    }

    private fun <T> collectWhileStarted(flow: Flow<T>, action: (T) -> Unit) {
        lifecycleScope.launch {
            repeatOnLifecycle(Lifecycle.State.STARTED) {
                flow.collect { action(it) }
            }
        }
    }

    private fun requestNotificationPermission(request: CompletableDeferred<Boolean>) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) {
            request.complete(false)
            return
        }
        pendingNotificationPermission = request
        privacyCover.onPromptShown()
        notificationPermission.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    private fun returnToDapp(redirect: String?) {
        val opened = redirect != null && try {
            startActivity(Intent(Intent.ACTION_VIEW, redirect.toUri()))
            true
        } catch (_: ActivityNotFoundException) {
            false
        }
        if (!opened) {
            moveTaskToBack(true)
        }
    }

    private fun setRecentsAppearance(darkTheme: Boolean) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            val color = walletSurfaceColor(darkTheme).toArgb()
            setTaskDescription(ActivityManager.TaskDescription.Builder().setBackgroundColor(color).setStatusBarColor(color).setNavigationBarColor(color).build())
        }
    }

    private fun isGemFocused(): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return true
        val windows = WindowInspector.getGlobalWindowViews().filter { it !== coverView }
        windows.filter(watchedWindows::add).forEach { it.viewTreeObserver.addOnWindowFocusChangeListener(windowFocusListener) }
        return windows.any { it.hasWindowFocus() }
    }

    private fun showCover() {
        if (coverView != null || isFinishing) return
        val cover = View(this).apply { setBackgroundColor(walletSurfaceColor(isDarkTheme).toArgb()) }
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.TYPE_APPLICATION,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.OPAQUE,
        ).apply {
            layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) fitInsetsTypes = 0
        }
        windowManager.addView(cover, params)
        coverView = cover
    }

    private fun hideCover() {
        coverView?.let(windowManager::removeView)
        coverView = null
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        privacyCover.onFocusChanged(isGemFocused())
    }

    override fun onStart() {
        super.onStart()
        if (!lockViewModel.onReturn()) privacyCover.onReturn()
    }

    override fun onStop() {
        super.onStop()
        privacyCover.onStop()
        if (!isChangingConfigurations) lockViewModel.onLeave()
    }

    override fun onResume() {
        super.onResume()
        systemAuthenticator.refreshEnrollment()
    }

    override fun onDestroy() {
        hideCover()
        if (!isChangingConfigurations) {
            systemAuthenticator.cancel()
        }
        super.onDestroy()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        viewModel.pendIntent(intent)
    }

    override fun requestAuth(auth: AuthRequest, onCancel: () -> Unit, onSuccess: () -> Unit) {
        systemAuthenticator.requestAuth(auth, onCancel, onSuccess)
    }
}
