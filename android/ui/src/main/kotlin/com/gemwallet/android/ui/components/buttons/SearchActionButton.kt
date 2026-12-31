package com.gemwallet.android.ui.components.buttons

import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.res.stringResource
import com.gemwallet.android.ui.icons.AppIcons

private const val SearchActionTag = "search"

@Composable
fun SearchActionButton(onClick: () -> Unit, modifier: Modifier = Modifier) {
    IconButton(onClick = onClick, modifier = modifier.testTag(SearchActionTag)) {
        Icon(
            imageVector = AppIcons.Search,
            tint = MaterialTheme.colorScheme.onSurface,
            contentDescription = stringResource(android.R.string.search_go),
        )
    }
}
