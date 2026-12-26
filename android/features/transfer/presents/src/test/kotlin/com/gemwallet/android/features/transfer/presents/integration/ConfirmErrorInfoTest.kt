package com.gemwallet.android.features.transfer.presents.integration

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gemwallet.android.features.transfer.presents.confirm.components.ConfirmErrorItem
import com.gemwallet.android.features.transfer.presents.confirm.components.ConfirmErrorSheets
import com.gemwallet.android.testkit.mockGemInfoTopic
import com.gemwallet.android.ui.components.InfoSheetEntity
import com.gemwallet.android.ui.components.infoSheet
import com.gemwallet.android.ui.localization.string
import com.gemwallet.android.ui.theme.WalletTheme
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.gemstone.GemConfirmErrorInfo
import uniffi.gemstone.GemConfirmErrorSheet
import uniffi.gemstone.GemInfoDescription

@RunWith(AndroidJUnit4::class)
class ConfirmErrorInfoTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val info = GemConfirmErrorInfo(sheet = GemConfirmErrorSheet.Malicious, asset = null, title = "", description = GemInfoDescription.MaliciousTransaction, acquire = null)
    private val sheet = mockGemInfoTopic().infoSheet()
    private var error by mutableStateOf<String?>("Error")
    private var presentedSheet by mutableStateOf<InfoSheetEntity?>(null)

    @Test
    fun openSheetStaysWhileARefreshReloadsTheSameProblem() {
        composeRule.setContent {
            WalletTheme {
                error?.let { ConfirmErrorItem(text = it, info = info, onSelectError = { presentedSheet = sheet }) }
                ConfirmErrorSheets(
                    acquireRequest = null,
                    presentedSheet = presentedSheet,
                    onDismissBottomSheetInfo = { presentedSheet = null },
                    onDismissAcquire = {},
                    onGetAsset = { _, _ -> },
                )
            }
        }
        composeRule.onNodeWithText("Error").performClick()
        val title = sheet.sheet.title.string(ApplicationProvider.getApplicationContext<Context>())
        composeRule.onNodeWithText(title).assertIsDisplayed()

        error = null

        composeRule.onNodeWithText(title).assertIsDisplayed()
    }
}
