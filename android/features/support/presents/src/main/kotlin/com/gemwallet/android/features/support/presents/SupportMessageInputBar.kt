package com.gemwallet.android.features.support.presents

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.text.input.TextFieldLineLimits
import androidx.compose.foundation.text.input.TextFieldState
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.icons.AppIcons
import com.gemwallet.android.ui.theme.actionIconSize
import com.gemwallet.android.ui.theme.mainActionHeight
import com.gemwallet.android.ui.theme.paddingDefault
import com.gemwallet.android.ui.theme.paddingHalfSmall
import com.gemwallet.android.ui.theme.paddingSmall

private val messageInputCornerRadius = 24.dp

@Composable
internal fun SupportMessageInputBar(state: TextFieldState, onPickImage: () -> Unit, onPickTransaction: () -> Unit, onSend: () -> Unit) {
    val canSend = state.text.isNotBlank()
    val focusRequester = remember { FocusRequester() }
    var showAttachMenu by remember { mutableStateOf(false) }

    LaunchedEffect(Unit) { focusRequester.requestFocus() }

    Row(
        modifier = Modifier.fillMaxWidth().padding(horizontal = paddingDefault, vertical = paddingSmall),
        verticalAlignment = Alignment.Bottom,
        horizontalArrangement = Arrangement.spacedBy(paddingHalfSmall),
    ) {
        Surface(
            color = MaterialTheme.colorScheme.surfaceContainerHighest,
            shape = RoundedCornerShape(messageInputCornerRadius),
            modifier = Modifier.weight(1f),
        ) {
            Row(verticalAlignment = Alignment.Bottom) {
                Box {
                    IconButton(onClick = { showAttachMenu = true }) {
                        Icon(
                            imageVector = AppIcons.AddCircleOutlined,
                            contentDescription = stringResource(R.string.common_add),
                            tint = MaterialTheme.colorScheme.secondary,
                        )
                    }
                    DropdownMenu(expanded = showAttachMenu, onDismissRequest = { showAttachMenu = false }) {
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.activity_title)) },
                            leadingIcon = { Icon(AppIcons.ElectricBolt, contentDescription = null) },
                            onClick = {
                                showAttachMenu = false
                                onPickTransaction()
                            },
                        )
                        DropdownMenuItem(
                            text = { Text(stringResource(R.string.library_select_from_photo_library)) },
                            leadingIcon = { Icon(AppIcons.ImageOutlined, contentDescription = null) },
                            onClick = {
                                showAttachMenu = false
                                onPickImage()
                            },
                        )
                    }
                }
                BasicTextField(
                    state = state,
                    modifier = Modifier.weight(1f).padding(end = paddingDefault).focusRequester(focusRequester),
                    textStyle = MaterialTheme.typography.bodyLarge.copy(color = MaterialTheme.colorScheme.onSurface),
                    cursorBrush = SolidColor(MaterialTheme.colorScheme.primary),
                    lineLimits = TextFieldLineLimits.MultiLine(maxHeightInLines = 5),
                    keyboardOptions = KeyboardOptions(imeAction = ImeAction.Send),
                    onKeyboardAction = { onSend() },
                    decorator = { inner ->
                        Box(
                            modifier = Modifier.heightIn(min = mainActionHeight),
                            contentAlignment = Alignment.CenterStart,
                        ) {
                            if (state.text.isEmpty()) {
                                Text(
                                    text = stringResource(R.string.support_message_placeholder),
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = MaterialTheme.colorScheme.secondary,
                                )
                            }
                            inner()
                        }
                    },
                )
            }
        }
        FilledIconButton(onClick = onSend, enabled = canSend, modifier = Modifier.size(actionIconSize)) {
            Icon(imageVector = AppIcons.Send, contentDescription = stringResource(R.string.wallet_send))
        }
    }
}
