package com.gemwallet.android.ui.components.screen

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.theme.alpha40
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.space8
import uniffi.gemstone.GemSecretPhrasePage

@Composable
fun PhrasePages(words: List<String>, pages: List<GemSecretPhrasePage>, pagerState: PagerState, modifier: Modifier = Modifier) {
    Column(
        modifier = modifier.fillMaxWidth(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        HorizontalPager(
            state = pagerState,
            pageSpacing = paddingDefault,
            verticalAlignment = Alignment.Top,
        ) { page ->
            PhraseLayout(words = words, rows = pages[page].rows)
        }
        if (pages.size > 1) {
            Row(
                modifier = Modifier.padding(top = space8),
                horizontalArrangement = Arrangement.spacedBy(space8),
            ) {
                pages.indices.forEach { page ->
                    val color = MaterialTheme.colorScheme.primary.takeIf { page == pagerState.currentPage }
                        ?: MaterialTheme.colorScheme.secondary.copy(alpha = alpha40)
                    Box(
                        modifier = Modifier
                            .size(space8)
                            .background(color, CircleShape),
                    )
                }
            }
            pages.getOrNull(pagerState.currentPage)?.let { page ->
                Text(
                    text = stringResource(R.string.secret_phrase_words_shown, page.wordsShown, words.size),
                    modifier = Modifier
                        .padding(top = space8)
                        .testTag("phrase_words_shown"),
                    color = MaterialTheme.colorScheme.secondary,
                    style = MaterialTheme.typography.bodyMedium,
                )
            }
        }
    }
}
