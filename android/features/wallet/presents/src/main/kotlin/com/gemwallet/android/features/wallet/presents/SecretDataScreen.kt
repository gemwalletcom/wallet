package com.gemwallet.android.features.wallet.presents

import androidx.annotation.StringRes
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.AppUrl
import com.gemwallet.android.features.wallet.viewmodels.SecretDataViewModel
import com.gemwallet.android.ui.DetectScreenshot
import com.gemwallet.android.ui.DisableScreenShooting
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.DocsInfoButton
import com.gemwallet.android.ui.components.buttons.CopyButton
import com.gemwallet.android.ui.components.clipboard.rememberClipboard
import com.gemwallet.android.ui.components.screen.LoadingScene
import com.gemwallet.android.ui.components.screen.PhrasePages
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.components.sensitiveData
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.theme.adaptivePadding
import com.gemwallet.android.ui.theme.alpha10
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingMiddle
import com.gemwallet.android.ui.theme.sceneContentPaddingValues
import com.gemwallet.android.ui.theme.space8
import uniffi.gemstone.GemSecretWarning
import uniffi.gemstone.GemWalletSecret
import uniffi.gemstone.privateKeyCopy
import uniffi.gemstone.secretPhraseCopy
import uniffi.gemstone.secretPhrasePages
import uniffi.gemstone.secretScreen

@Composable
fun SecretDataScreen(onCancel: () -> Unit, viewModel: SecretDataViewModel = hiltViewModel()) {
    DisableScreenShooting()
    DetectScreenshot(viewModel.secretKind)

    val result by viewModel.secret.collectAsStateWithLifecycle()

    val context = LocalContext.current
    val clipboard = rememberClipboard()

    val secret = result?.getOrNull()
    val screen = secretScreen(viewModel.secretKind, false)
    val title = screen.title.string(context)
    if (secret == null) {
        if (result == null) {
            LoadingScene(title = title, onCancel)
        } else {
            SecretDataErrorScene(title = title, onCancel = onCancel)
        }
        return
    }

    Scene(
        title = title,
        padding = sceneContentPaddingValues(),
        actions = {
            DocsInfoButton(AppUrl.secretSecurity(viewModel.secretKind))
        },
        onClose = onCancel,
    ) {
        val warningHorizontalPadding = adaptivePadding(default = paddingDefault, compact = paddingMiddle)

        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(paddingDefault),
        ) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(
                        color = MaterialTheme.colorScheme.error.copy(alpha = alpha10),
                        shape = MaterialTheme.shapes.small,
                    )
                    .padding(horizontal = warningHorizontalPadding, vertical = paddingDefault),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(space8),
            ) {
                when (screen.warning) {
                    GemSecretWarning.DO_NOT_SHARE -> DoNotShareWarning(title = R.string.secret_phrase_do_not_share_title, description = R.string.secret_phrase_do_not_share_description)

                    GemSecretWarning.DO_NOT_SHARE_PRIVATE_KEY -> DoNotShareWarning(title = R.string.private_key_do_not_share_title, description = R.string.private_key_do_not_share_description)

                    GemSecretWarning.SAVE_SAFELY -> Text(
                        modifier = Modifier.fillMaxWidth(),
                        text = stringResource(id = R.string.secret_phrase_save_phrase_safely),
                        color = MaterialTheme.colorScheme.error,
                        textAlign = TextAlign.Center,
                    )
                }
            }

            when (secret) {
                is GemWalletSecret.PrivateKey -> {
                    Text(
                        text = secret.key,
                        modifier = Modifier.sensitiveData(),
                        style = MaterialTheme.typography.titleMedium,
                        textAlign = TextAlign.Center,
                    )
                    secret.scope.string(LocalContext.current)?.let { scope ->
                        Text(
                            text = scope,
                            modifier = Modifier.testTag("private_key_scope"),
                            color = MaterialTheme.colorScheme.secondary,
                            textAlign = TextAlign.Center,
                        )
                    }
                }

                is GemWalletSecret.Words -> {
                    val pages = remember(secret.words.size) { secretPhrasePages(secret.words.size) }
                    PhrasePages(words = secret.words, pages = pages, pagerState = rememberPagerState { pages.size })
                }
            }

            CopyButton(
                onClick = {
                    val copy = when (secret) {
                        is GemWalletSecret.PrivateKey -> privateKeyCopy(secret.key)
                        is GemWalletSecret.Words -> secretPhraseCopy(secret.words)
                    }
                    clipboard.copy(copy)
                },
            )
        }
    }
}

@Composable
private fun DoNotShareWarning(@StringRes title: Int, @StringRes description: Int) {
    Text(
        modifier = Modifier.fillMaxWidth(),
        text = stringResource(id = title),
        color = MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.titleMedium,
        textAlign = TextAlign.Center,
    )
    Text(
        modifier = Modifier.fillMaxWidth(),
        text = stringResource(id = description),
        color = MaterialTheme.colorScheme.error,
        textAlign = TextAlign.Center,
    )
}

@Composable
internal fun SecretDataErrorScene(title: String, onCancel: () -> Unit) {
    Scene(
        title = title,
        padding = sceneContentPaddingValues(),
        onClose = onCancel,
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(paddingDefault),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                modifier = Modifier.fillMaxWidth(),
                text = stringResource(R.string.errors_keystore_access),
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodyLarge,
                textAlign = TextAlign.Center,
            )
        }
    }
}
