package com.gemwallet.android.ui.components.screen

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.displayCutout
import androidx.compose.foundation.layout.imeAnimationSource
import androidx.compose.foundation.layout.imeAnimationTarget
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.systemBars
import androidx.compose.foundation.layout.union
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.BottomSheetDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SheetState
import androidx.compose.material3.SheetValue
import androidx.compose.material3.Surface
import androidx.compose.material3.rememberBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.unit.dp
import com.gemwallet.android.ui.components.dialog.DialogBar
import com.gemwallet.android.ui.theme.SheetSizing
import com.gemwallet.android.ui.theme.alpha20
import com.gemwallet.android.ui.theme.alpha40
import com.gemwallet.android.ui.theme.paddingSmall
import com.gemwallet.android.ui.theme.space4
import kotlinx.coroutines.isActive

enum class SheetExpansion {
    Partial,
    Full,
}

private val dragHandleWidth = 32.dp
private val dragHandleHeight = space4

@Composable
fun SheetDragHandle(modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier.padding(vertical = paddingSmall),
        color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = alpha40),
        shape = MaterialTheme.shapes.extraLarge,
    ) {
        Box(Modifier.size(width = dragHandleWidth, height = dragHandleHeight))
    }
}

@Composable
fun <T : Any> ModalBottomSheet(
    item: T?,
    onDismissRequest: () -> Unit,
    modifier: Modifier = Modifier,
    expansion: SheetExpansion = SheetExpansion.Partial,
    containerColor: Color = MaterialTheme.colorScheme.surface,
    shape: Shape = RoundedCornerShape(topStart = SheetSizing.cornerSize, topEnd = SheetSizing.cornerSize),
    title: (@Composable (T) -> String)? = null,
    onBack: (() -> Unit)? = null,
    onConfirm: (() -> Unit)? = null,
    isConfirmEnabled: Boolean = true,
    dragHandle: (@Composable () -> Unit)? = { SheetDragHandle() },
    content: @Composable ColumnScope.(T) -> Unit,
) {
    var closingItem by remember { mutableStateOf(item) }
    if (item != null) closingItem = item
    val presentedItem = closingItem ?: return

    ModalBottomSheet(
        isVisible = item != null,
        onDismissRequest = onDismissRequest,
        modifier = modifier,
        expansion = expansion,
        containerColor = containerColor,
        shape = shape,
        title = title?.invoke(presentedItem),
        onBack = onBack,
        onConfirm = onConfirm,
        isConfirmEnabled = isConfirmEnabled,
        dragHandle = dragHandle,
    ) {
        content(presentedItem)
    }
}

@OptIn(ExperimentalMaterial3Api::class, ExperimentalLayoutApi::class, ExperimentalComposeUiApi::class)
@Composable
fun ModalBottomSheet(
    isVisible: Boolean,
    onDismissRequest: () -> Unit,
    modifier: Modifier = Modifier,
    expansion: SheetExpansion = SheetExpansion.Partial,
    containerColor: Color = MaterialTheme.colorScheme.surface,
    shape: Shape = RoundedCornerShape(topStart = SheetSizing.cornerSize, topEnd = SheetSizing.cornerSize),
    title: String? = null,
    onBack: (() -> Unit)? = null,
    onConfirm: (() -> Unit)? = null,
    isConfirmEnabled: Boolean = true,
    isConfirmLoading: Boolean = false,
    actions: @Composable RowScope.() -> Unit = {},
    dragHandle: (@Composable () -> Unit)? = { SheetDragHandle() },
    content: @Composable ColumnScope.() -> Unit,
) {
    var isPresented by remember { mutableStateOf(isVisible) }

    LaunchedEffect(isVisible) {
        if (isVisible) {
            isPresented = true
        }
    }

    if (!isPresented) return

    val sheetState = rememberBottomSheetState(
        initialValue = SheetValue.Hidden,
        enabledValues = when (expansion) {
            SheetExpansion.Partial -> setOf(SheetValue.Hidden, SheetValue.PartiallyExpanded, SheetValue.Expanded)
            SheetExpansion.Full -> setOf(SheetValue.Hidden, SheetValue.Expanded)
        },
    )
    var ownsKeyboard by remember { mutableStateOf(false) }
    LaunchedEffect(isVisible) {
        if (isVisible) {
            sheetState.show()
        } else {
            try {
                sheetState.hide()
            } finally {
                if (isActive) isPresented = false
            }
        }
    }
    LaunchedEffect(ownsKeyboard) {
        if (ownsKeyboard && sheetState.targetValue == SheetValue.PartiallyExpanded) {
            sheetState.expand()
        }
    }

    androidx.compose.material3.ModalBottomSheet(
        onDismissRequest = onDismissRequest,
        modifier = modifier.onFocusChanged { ownsKeyboard = it.hasFocus }.semantics { testTagsAsResourceId = true },
        sheetState = sheetState,
        scrimColor = MaterialTheme.colorScheme.onSurface.copy(alpha = alpha20),
        shape = shape,
        containerColor = containerColor,
        dragHandle = if (title != null) null else dragHandle,
        contentWindowInsets = {
            when {
                sheetState.targetValue == sheetState.currentValue -> BottomSheetDefaults.modalWindowInsets
                sheetState.targetValue == SheetValue.Hidden -> sheetWindowInsets(WindowInsets.imeAnimationSource)
                ownsKeyboard -> sheetWindowInsets(WindowInsets.imeAnimationTarget)
                else -> sheetWindowInsets(WindowInsets())
            }
        },
        content = { SheetContent(sheetState, onDismissRequest, title, onBack, onConfirm, isConfirmEnabled, isConfirmLoading, actions, content) },
    )
}

@Composable
private fun sheetWindowInsets(keyboard: WindowInsets): WindowInsets = WindowInsets.systemBars
    .union(WindowInsets.displayCutout)
    .union(keyboard)
    .only(WindowInsetsSides.Vertical)

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun ColumnScope.SheetContent(
    sheetState: SheetState,
    onDismissRequest: () -> Unit,
    title: String?,
    onBack: (() -> Unit)?,
    onConfirm: (() -> Unit)?,
    isConfirmEnabled: Boolean,
    isConfirmLoading: Boolean,
    actions: @Composable RowScope.() -> Unit,
    content: @Composable ColumnScope.() -> Unit,
) {
    val keyboard = LocalSoftwareKeyboardController.current
    val isLeaving = sheetState.currentValue != SheetValue.Hidden && sheetState.targetValue == SheetValue.Hidden
    LaunchedEffect(isLeaving) {
        if (isLeaving) {
            keyboard?.hide()
        }
    }
    BackHandler(enabled = onBack != null) { onBack?.invoke() }
    if (title != null) {
        DialogBar(onDismissRequest = onDismissRequest, title = title, onBack = onBack, onConfirm = onConfirm, isConfirmEnabled = isConfirmEnabled, isConfirmLoading = isConfirmLoading, actions = actions)
    }
    content()
}
