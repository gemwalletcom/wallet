package com.gemwallet.android.features.transfer.presents.integration

import android.content.Context
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertTextEquals
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextInput
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.features.transfer.presents.confirm.components.FeeDetails
import com.gemwallet.android.model.text
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockGemAssetItemRow
import com.gemwallet.android.testkit.mockGemCustomFeeSession
import com.gemwallet.android.testkit.mockGemFeeAmount
import com.gemwallet.android.testkit.mockGemFeeAsset
import com.gemwallet.android.testkit.mockGemFeeRateRow
import com.gemwallet.android.testkit.mockGemFeeRateRows
import com.gemwallet.android.testkit.mockGemFormattedNumber
import com.gemwallet.android.testkit.mockGemNetworkFeeScreen
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.localization.text
import com.gemwallet.android.ui.theme.WalletTheme
import com.wallet.core.primitives.AssetId
import com.wallet.core.primitives.Chain
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.gemstone.FeePriority
import uniffi.gemstone.GemConfirmFeeSelection
import uniffi.gemstone.GemFeeRateKind
import uniffi.gemstone.GemListRowTitle
import uniffi.gemstone.GemNetworkFeeChange
import uniffi.gemstone.GemNumberUnit
import java.math.BigInteger

@RunWith(AndroidJUnit4::class)
class FeeDetailsTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val custom = mockGemCustomFeeSession(
        rows = mockGemFeeRateRows(
            rows = listOf(mockGemFeeRateRow(kind = GemFeeRateKind.Custom, title = GemListRowTitle.CUSTOM_FEE)),
            showsOptions = true,
        ),
    )
    private var screen by mutableStateOf(mockGemNetworkFeeScreen(rates = custom.rows, custom = custom))
    private var saved: GemNetworkFeeChange? = null
    private val context = ApplicationProvider.getApplicationContext<Context>()

    @Test
    fun typedCustomFeeSurvivesRefresh() {
        showFeeDetails()
        composeRule.onNodeWithText(context.getString(R.string.fee_rate_custom)).performClick()
        composeRule.onNode(hasSetTextAction()).performTextInput("25")

        screen = mockGemNetworkFeeScreen(rates = custom.rows, custom = custom.copy(price = 2.0))

        composeRule.onNode(hasSetTextAction()).assertTextEquals("25")
    }

    @Test
    fun theNetworkFeeShowsItsAmount() {
        val amount = mockGemFormattedNumber(value = 0.1686, unit = GemNumberUnit.Symbol("ADA"))
        screen = mockGemNetworkFeeScreen(fee = mockGemFeeAmount(amount = amount, fiat = mockGemFormattedNumber(value = 0.034, unit = GemNumberUnit.Currency("USD"))))

        showFeeDetails()

        composeRule.onNodeWithText(amount.text()).assertIsDisplayed()
    }

    @Test
    fun theCustomFeeEstimateShowsItsAmount() {
        val priced = custom.copy(loadedFee = BigInteger.valueOf(21_000), price = 2.0)
        val fee = requireNotNull(priced.viewState().fee)
        screen = mockGemNetworkFeeScreen(rates = priced.rows, custom = priced)

        showFeeDetails()
        composeRule.onNodeWithText(context.getString(R.string.fee_rate_custom)).performClick()

        composeRule.onNodeWithText(fee.amount.text()).assertIsDisplayed()
    }

    @Test
    fun aSpeedIsSavedOnlyWhenTheSheetIsConfirmed() {
        val fast = GemFeeRateKind.Priority(FeePriority.FAST)
        screen = mockGemNetworkFeeScreen(
            rates = mockGemFeeRateRows(
                rows = listOf(
                    mockGemFeeRateRow(kind = GemFeeRateKind.Priority(FeePriority.NORMAL), title = GemListRowTitle.NORMAL_FEE, isSelected = true),
                    mockGemFeeRateRow(kind = fast, title = GemListRowTitle.FAST_FEE),
                ),
                showsOptions = true,
            ),
        )
        showFeeDetails()

        composeRule.onNodeWithText(GemListRowTitle.FAST_FEE.text(context)).performClick()
        assertNull(saved)

        composeRule.onNodeWithContentDescription(context.getString(R.string.common_done)).performClick()
        assertEquals(GemNetworkFeeChange(selection = GemConfirmFeeSelection.Priority(FeePriority.FAST)), saved)
    }

    @Test
    fun aPickedFeeAssetShowsOnTheNetworkFeeAndIsSavedWithTheCheckmark() {
        val picked = mockGemFeeAsset(asset = mockAsset(id = AssetId(Chain.Tempo, "usdt0")).toGem(), row = mockGemAssetItemRow(title = "USDT0"))
        val feeAsset = mockGemFeeAsset(asset = mockAsset(id = AssetId(Chain.Tempo, "pathusd")).toGem(), row = mockGemAssetItemRow(title = "PathUSD"))
        screen = mockGemNetworkFeeScreen(feeAsset = feeAsset, feeAssets = listOf(feeAsset, picked))
        showFeeDetails()

        composeRule.onNodeWithText("PathUSD").performClick()
        composeRule.onNodeWithText("USDT0").performClick()
        composeRule.onNodeWithText(context.getString(R.string.transfer_network_fee)).assertIsDisplayed()
        composeRule.onNodeWithText("USDT0").assertIsDisplayed()
        composeRule.onNodeWithText("PathUSD").assertDoesNotExist()
        assertNull(saved)

        composeRule.onNodeWithContentDescription(context.getString(R.string.common_done)).performClick()
        assertEquals(GemNetworkFeeChange(feeAssetId = picked.asset.id), saved)
    }

    private fun showFeeDetails() {
        composeRule.setContent {
            WalletTheme {
                FeeDetails(
                    isVisible = true,
                    screen = screen,
                    onConfirm = { saved = it },
                    onCancel = {},
                )
            }
        }
    }
}
