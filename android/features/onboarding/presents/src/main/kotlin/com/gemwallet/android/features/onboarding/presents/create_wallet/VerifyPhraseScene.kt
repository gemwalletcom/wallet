package com.gemwallet.android.features.onboarding.presents.create_wallet

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.key
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.features.onboarding.presents.create_wallet.components.WordChip
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.CenteredDescriptionText
import com.gemwallet.android.ui.components.buttons.MainActionButton
import com.gemwallet.android.ui.components.screen.PhraseLayout
import com.gemwallet.android.ui.components.screen.Scene
import com.gemwallet.android.ui.models.buttonState
import com.gemwallet.android.ui.theme.SceneSizing
import com.gemwallet.android.ui.theme.Spacer16
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.sceneContentPaddingValues
import com.gemwallet.android.ui.theme.space8
import uniffi.gemstone.GemVerifyPhraseViewState

private const val CHOICES_IN_A_ROW = 3

@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun VerifyPhraseScene(state: GemVerifyPhraseViewState, choices: List<String>, words: List<String>, onPick: (Int) -> Boolean, onDone: () -> Unit, onCancel: () -> Unit) {
    Scene(
        title = stringResource(id = R.string.transfer_confirm),
        onClose = onCancel,
        padding = sceneContentPaddingValues(horizontalOnly = true),
        mainAction = {
            MainActionButton(
                title = stringResource(id = R.string.common_continue),
                state = state.button.buttonState(),
            ) {
                onDone()
            }
        },
    ) {
        Column(
            modifier = Modifier.verticalScroll(rememberScrollState()),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            CenteredDescriptionText(stringResource(R.string.secret_phrase_confirm_quick_test_title))
            Spacer16()
            PhraseLayout(
                words = words,
                rows = state.rows,
                modifier = Modifier.widthIn(max = SceneSizing.contentMaxWidth),
                highlightIndex = state.nextIndex,
            )
            FlowRow(
                modifier = Modifier
                    .padding(vertical = paddingDefault)
                    .widthIn(max = SceneSizing.contentMaxWidth)
                    .fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(space8),
                verticalArrangement = Arrangement.spacedBy(space8),
                maxItemsInEachRow = CHOICES_IN_A_ROW,
            ) {
                state.choices.forEach { choice ->
                    key(choice) {
                        WordChip(choices.getOrElse(choice) { "" }, Modifier.weight(1f)) { onPick(choice) }
                    }
                }
            }
        }
    }
}
