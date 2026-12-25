package com.gemwallet.android.features.transfer.presents.receive

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.features.transfer.presents.receive.components.ReceiveQrCard
import com.gemwallet.android.features.transfer.presents.receive.components.receiveQrLargeWidth
import com.gemwallet.android.features.transfer.viewmodels.receive.LightningReceiveViewModel
import com.gemwallet.android.features.transfer.viewmodels.receive.LightningReceiveViewModel.State
import com.gemwallet.android.model.AuthRequest
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.RefreshOnTimer
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.clipboard.rememberClipboard
import com.gemwallet.android.ui.components.screen.FatalStateScene
import com.gemwallet.android.ui.components.screen.LoadingScene
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.format.rowDateFormatter
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.requestAuth
import com.gemwallet.android.ui.shareText
import com.gemwallet.android.ui.theme.paddingDefault
import uniffi.gemstone.GemLightningReceive
import java.time.ZoneId

@Composable
fun LightningReceiveScreen(closeIcon: Boolean, onCancel: () -> Unit) {
    val viewModel: LightningReceiveViewModel = hiltViewModel()
    val state by viewModel.state.collectAsStateWithLifecycle()
    val refreshIntervalMillis by viewModel.refreshIntervalMillis.collectAsStateWithLifecycle()
    val context = LocalContext.current
    val title = stringResource(R.string.wallet_receive)
    val unlock = { context.requestAuth(AuthRequest.Default, onCancel = {}, onSuccess = viewModel::onRetry) }

    DisposableEffect(viewModel) {
        viewModel.onOpen()
        onDispose { viewModel.onClose() }
    }

    LaunchedEffect(state) {
        when (state) {
            State.Locked -> unlock()
            State.Received -> onCancel()
            State.Loading, State.Unavailable, is State.Ready -> Unit
        }
    }

    when (val current = state) {
        State.Loading, State.Received -> LoadingScene(title = title, onCancel = onCancel, closeIcon = closeIcon)

        State.Locked -> Scene(
            title = title,
            onClose = onCancel,
            closeIcon = closeIcon,
            mainAction = { MainActionButton(title = stringResource(R.string.lock_unlock), onClick = unlock) },
        ) {}

        State.Unavailable -> FatalStateScene(title = title, message = stringResource(R.string.common_not_available), onCancel = onCancel, onTryAgain = viewModel::onRetry, closeIcon = closeIcon)

        is State.Ready -> {
            RefreshOnTimer(refreshIntervalMillis, viewModel::refresh)
            LightningReceiveScene(title = title, closeIcon = closeIcon, receive = current.receive, onCancel = onCancel)
        }
    }
}

@Composable
private fun LightningReceiveScene(title: String, closeIcon: Boolean, receive: GemLightningReceive, onCancel: () -> Unit) {
    val context = LocalContext.current
    val clipboard = rememberClipboard()
    val shareTitle = stringResource(R.string.common_share)
    val expiration = context.rowDateFormatter().section(receive.expiresAt, ZoneId.systemDefault(), LocalConfiguration.current.locales[0])
    val onCopy = { clipboard.copy(receive.copy) }

    Scene(
        title = title,
        onClose = onCancel,
        closeIcon = closeIcon,
        actions = {
            IconButton({ context.shareText(subject = null, text = receive.copy.value, chooserTitle = shareTitle) }) {
                Icon(AppIcons.Share, shareTitle)
            }
        },
        mainAction = { MainActionButton(title = stringResource(R.string.common_copy), icon = AppIcons.ContentCopy, onClick = onCopy) },
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f)
                .verticalScroll(rememberScrollState())
                .padding(horizontal = paddingDefault),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            ReceiveQrCard(content = receive.qr, caption = receive.copy.display, onCopy = onCopy, imageSize = receiveQrLargeWidth())
            Text(
                modifier = Modifier.padding(top = paddingDefault),
                text = "${stringResource(R.string.common_expiration)}: $expiration",
                color = MaterialTheme.colorScheme.secondary,
                style = MaterialTheme.typography.bodyMedium,
                textAlign = TextAlign.Center,
            )
        }
    }
}
