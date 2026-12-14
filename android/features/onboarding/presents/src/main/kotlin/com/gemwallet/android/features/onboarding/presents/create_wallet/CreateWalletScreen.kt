package com.gemwallet.android.features.onboarding.presents.create_wallet

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.tooling.preview.Devices
import androidx.compose.ui.tooling.preview.Preview
import androidx.hilt.lifecycle.viewmodel.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.gemwallet.android.features.onboarding.presents.components.LoadingDialog
import com.gemwallet.android.features.onboarding.viewmodels.create_wallet.CreateWalletViewModel
import com.gemwallet.android.model.AuthRequest
import com.gemwallet.android.ui.DetectScreenshot
import com.gemwallet.android.ui.DisableScreenShooting
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.animation.navigationSlideTransition
import com.gemwallet.android.ui.components.buttons.CopyButton
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.clipboard.rememberClipboard
import com.gemwallet.android.ui.components.screen.PhrasePages
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.requestAuth
import com.gemwallet.android.ui.theme.SceneSizing
import com.gemwallet.android.ui.theme.Spacer16
import com.gemwallet.android.ui.theme.WalletTheme
import com.gemwallet.android.ui.theme.sceneContentPaddingValues
import com.gemwallet.android.ui.theme.space8
import kotlinx.coroutines.launch
import uniffi.gemstone.GemButtonState
import uniffi.gemstone.GemSecretPhrasePage
import uniffi.gemstone.GemWalletSecretKind
import uniffi.gemstone.secretPhrasePages

@Composable
fun CreateWalletScreen(onCancel: () -> Unit, onCreated: () -> Unit) {
    DisableScreenShooting()
    DetectScreenshot(GemWalletSecretKind.PHRASE)

    val context = LocalContext.current
    val clipboard = rememberClipboard()
    val viewModel: CreateWalletViewModel = hiltViewModel()
    val uiState by viewModel.uiState.collectAsStateWithLifecycle()
    val errorText by viewModel.errorText.collectAsStateWithLifecycle()
    val verificationState by viewModel.verificationState.collectAsStateWithLifecycle()
    val verifiedWords by viewModel.verifiedWords.collectAsStateWithLifecycle()
    val verificationChoices by viewModel.verificationChoices.collectAsStateWithLifecycle()
    val isCreated by viewModel.isCreated.collectAsStateWithLifecycle()
    val pages = remember(uiState.data.size) { secretPhrasePages(uiState.data.size) }
    val pagerState = rememberPagerState { pages.size }

    LaunchedEffect(isCreated) {
        if (isCreated) {
            viewModel.onCreatedHandled()
            onCreated()
        }
    }

    BackHandler(uiState.isShowSafeMessage) {
        viewModel.dismissSafeMessage()
    }

    AnimatedContent(
        targetState = uiState.isShowSafeMessage,
        transitionSpec = {
            navigationSlideTransition(forward = targetState)
        },
        label = "phrase",
    ) { state ->
        when (state) {
            true -> verificationState?.let { verification ->
                VerifyPhraseScene(
                    state = verification,
                    choices = verificationChoices,
                    words = verifiedWords,
                    onPick = viewModel::onPickWord,
                    onDone = { context.requestAuth(AuthRequest.Default) { viewModel.createWallet() } },
                    onCancel = viewModel::dismissSafeMessage,
                )
            }

            false -> CreateWalletScene(words = uiState.data, pages = pages, pagerState = pagerState, dataError = errorText) { action ->
                when (action) {
                    CreateWalletAction.Copy -> clipboard.copy(viewModel.phraseCopy())
                    CreateWalletAction.Continue -> viewModel.confirmPhrase()
                    CreateWalletAction.Cancel -> onCancel()
                }
            }
        }
    }
    if (verificationState?.button == GemButtonState.LOADING) {
        LoadingDialog()
    }
}

@Composable
private fun CreateWalletScene(words: List<String>, pages: List<GemSecretPhrasePage>, pagerState: PagerState, dataError: String?, onAction: (CreateWalletAction) -> Unit) {
    val scope = rememberCoroutineScope()
    val hasNextPage = pagerState.currentPage < pages.lastIndex
    Scene(
        title = stringResource(id = R.string.wallet_new_title),
        onClose = { onAction(CreateWalletAction.Cancel) },
        padding = sceneContentPaddingValues(),
        mainAction = {
            Column(
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(space8),
            ) {
                CopyButton(onClick = { onAction(CreateWalletAction.Copy) })
                MainActionButton(
                    title = stringResource(id = if (hasNextPage) R.string.common_next else R.string.common_continue),
                    onClick = {
                        if (hasNextPage) {
                            scope.launch { pagerState.animateScrollToPage(pagerState.currentPage + 1) }
                        } else {
                            onAction(CreateWalletAction.Continue)
                        }
                    },
                )
            }
        },
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            if (dataError != null) {
                Text(text = dataError)
            } else {
                Text(
                    text = stringResource(id = R.string.secret_phrase_save_phrase_safely),
                    textAlign = TextAlign.Center,
                    color = MaterialTheme.colorScheme.secondary,
                )
                Spacer16()
                PhrasePages(
                    words = words,
                    pages = pages,
                    pagerState = pagerState,
                    modifier = Modifier.widthIn(max = SceneSizing.contentMaxWidth),
                )
            }
        }
    }
}

@Composable
@Preview
@Preview(name = "Pixel 2", device = Devices.PIXEL_2)
@Preview(name = "Pixel 3", device = Devices.PIXEL_3)
@Preview(name = "Pixel 4", device = Devices.PIXEL_4)
@Preview(name = "Nexus 5", device = Devices.NEXUS_5)
@Preview(name = "Nexus 7", device = Devices.NEXUS_7)
fun PreviewCreateWalletScene() {
    val words = listOf(
        "cinnamon", "two", "three", "cinnamon", "five", "six",
        "seven", "eight", "cinnamon", "ten", "eleven", "twelve",
        "cinnamon", "two", "three", "cinnamon", "five", "six",
        "seven", "eight", "cinnamon", "ten", "eleven", "twelve",
    )
    WalletTheme {
        Column {
            CreateWalletScene(
                words = words,
                pages = secretPhrasePages(words.size),
                pagerState = rememberPagerState { 2 },
                dataError = null,
                onAction = {},
            )
        }
    }
}
